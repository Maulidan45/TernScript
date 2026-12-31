// Minimal browser/Node host ABI for the alpha scalar compiler. No DOM HTML injection.
export async function instantiateTern(bytes, write = console.log, uiRoot = null, onError = console.error, apiGrant = null) {
  const module = await WebAssembly.compile(bytes);
  const allowed = new Set(["tern_print_i64","tern_print_f64","tern_print_bool","tern_print_str","tern_print_newline","tern_strcmp","tern_trap","tern_bounds_trap","tern_assert_trap","tern_ui_set_text","tern_ui_set_classes","tern_ui_set_int","tern_ui_get_int","tern_ui_on_click","tern_ui_on_click_int","tern_ui_remove","tern_ui_create","tern_ui_state_int","tern_ui_read_state","tern_ui_set_state","tern_ui_bind_int","tern_ui_input","tern_ui_input_int","tern_ui_enabled","tern_api_start","tern_api_get_word","tern_api_cancel","tern_api_text_start","tern_api_take_text","tern_json_valid","tern_json_exists","tern_json_is_null","tern_json_get_int","tern_json_get_float","tern_json_get_bool","tern_json_get_text","tern_json_size","tern_json_quote","tern_text_new","tern_text_from_int","tern_text_from_bool","tern_text_parse_int_valid","tern_text_parse_int_value","tern_text_parse_float_valid","tern_text_parse_float_value","tern_text_parse_bool_word","tern_text_trim","tern_text_clone","tern_text_bytes","tern_text_chars","tern_text_equals","tern_text_append","tern_text_print","tern_text_live","tern_text_drop","tern_text_contains","tern_text_find","tern_text_slice","tern_text_concat","tern_text_append_text","tern_text_replace","tern_ui_input_text","tern_ui_read_text","tern_ui_set_text_owned","tern_list_list","tern_list_clone","tern_list_len","tern_list_get","tern_list_set","tern_list_push","tern_list_pop","tern_list_clear","tern_list_live","tern_list_drop","tern_list_typed_list","tern_list_typed_clone","tern_list_typed_len","tern_list_typed_get","tern_list_typed_set","tern_list_typed_push","tern_list_typed_pop","tern_list_typed_clear","tern_list_typed_drop"]);
  for (const imp of WebAssembly.Module.imports(module)) {
    if (imp.kind !== "function" || imp.module !== "env" || !allowed.has(imp.name))
      throw new Error("Unexpected TernScript import: " + imp.module + "." + imp.name);
  }
  const usesHeap=WebAssembly.Module.imports(module).some(i=>i.name.startsWith("tern_list_")||i.name.startsWith("tern_text_")||i.name.startsWith("tern_json_")||["tern_ui_read_text","tern_ui_set_text_owned","tern_api_text_start","tern_api_take_text"].includes(i.name));
  let instance;
  const str = (ptr,limit = 1024*1024) => {
    const mem = new Uint8Array(instance.exports.memory.buffer);
    const start = ptr >>> 0;
    if (start >= mem.length) throw new RangeError("String pointer out of bounds");
    let end = start;
    while (end < mem.length && mem[end] !== 0 && end-start<=limit) end++;
    if (end === mem.length || end-start>limit) throw new RangeError("Unterminated or oversized string");
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM:true }).decode(mem.subarray(start,end));
  };
  const cleanups=[], created=[], signals=new Map();
  let disposed=false, ran=false, bindingCount=0, executing=false, intEventCount=0, readingEventMeta=false;
  // Per-instance affine Text registry. UTF-8 logical budget, not an estimate of
  // JS engine heap RSS. Handles are never memory addresses or reused.
  const owners=new Map(),MAX_TEXT=1024*1024,MAX_BYTES=64*MAX_TEXT,MAX_LIVE=1024,DOM_TEXT=16384;
  let textSeq=0n,textBytes=0;
  const textFault=message=>{throw new Error("TERN-R0501: "+message)};
  function textGuard(){if(disposed||!executing)textFault("Text outside live invocation")}
  function utf8Length(value,limit=MAX_TEXT){
    if(typeof value!=="string"||value.length>limit)textFault("Text payload budget exceeded");
    let n=0;
    for(const scalar of value){
      const cp=scalar.codePointAt(0);
      if(cp===0||(cp>=0xd800&&cp<=0xdfff))textFault("invalid Unicode or NUL");
      n+=cp<0x80?1:cp<0x800?2:cp<0x10000?3:4;
      if(n>limit)textFault("Text payload budget exceeded");
    }
    return n
  }
  function fitText(n){
    if(!Number.isSafeInteger(n)||n<0||n>MAX_TEXT||textBytes+n>MAX_BYTES)textFault("Text payload budget exceeded");
  }
  function fitNew(n){
    textGuard();fitText(n);
    if(owners.size>=MAX_LIVE)textFault("too many live Text owners");
    if(textSeq>=9223372036854775807n)textFault("Text handle space exhausted");
  }
  function makeText(value,n){
    if(n===undefined)n=utf8Length(value);
    fitNew(n);
    const id=++textSeq;owners.set(id,{value,bytes:n});textBytes+=n;return id
  }
  function textOwner(id){
    textGuard();
    if(typeof id!=="bigint"||!owners.has(id))textFault("invalid or released Text handle");
    return owners.get(id)
  }
  // These scalar conversion imports independently require exactly one i64
  // argument even when called by forged Wasm with an incorrect signature.
  function conversion(fn){
    return (...args)=>{
      textGuard();
      if(args.length!==1||typeof args[0]!=="bigint"||args[0]< -9223372036854775808n||args[0]>9223372036854775807n)
        textFault("invalid conversion word");
      return fn(args[0])
    }
  }
  function parseTextInt(s){
    if(s==="0")return 0n;
    if(s.length===0||s.length>20)return null;
    const first=s[0]==="-"?1:0;
    if(first===s.length||s.charCodeAt(first)<49||s.charCodeAt(first)>57)return null;
    for(let i=first+1;i<s.length;i++){const c=s.charCodeAt(i);if(c<48||c>57)return null}
    const n=BigInt(s);return n< -9223372036854775808n||n>9223372036854775807n?null:n
  }
  function parseTextFloat(s){
    if(s.length===0||s.length>128)return null;
    const match=/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$/.exec(s);
    if(!match||match[0]!==s)return null;
    const v=Number(s),mantissa=s.split(/[eE]/,1)[0];
    return !Number.isFinite(v)||(v===0&&/[1-9]/.test(mantissa))?null:v;
  }
  function trimTextAscii(s){
    const space=c=>c===32||c===9||c===10||c===13;
    let a=0,b=s.length;
    while(a<b&&space(s.charCodeAt(a)))a++;
    while(b>a&&space(s.charCodeAt(b-1)))b--;
    return s.slice(a,b)
  }
  function scalarCount(value){let n=0;for(const _ of value)n++;return n}
  function textStatic(p){textGuard();try{return str(p,MAX_TEXT)}catch{textFault("invalid or oversized static UTF-8 string")}}
  function appendOwner(id,suffix,n){
    const owner=textOwner(id);
    if(owner.bytes+n>MAX_TEXT)textFault("Text size limit exceeded");
    fitText(n);
    owner.value+=suffix;owner.bytes+=n;textBytes+=n
  }
  function sliceText(id,start,end){
    const value=textOwner(id).value;
    if(start<0n||end<start||end>BigInt(value.length))textFault("Text slice out of bounds");
    let a=-1,b=-1,i=0,offset=0;
    const lo=Number(start),hi=Number(end);
    for(const scalar of value){
      if(i===lo)a=offset;
      if(i===hi){b=offset;break}
      offset+=scalar.length;i++;
    }
    if(i===lo)a=offset;
    if(i===hi)b=offset;
    if(a<0||b<0)textFault("Text slice out of bounds");
    const part=value.slice(a,b);return makeText(part)
  }
  function replaceText(id,needlePtr,replacementPtr){
    const owner=textOwner(id),value=owner.value,needle=textStatic(needlePtr),replacement=textStatic(replacementPtr);
    const needleBytes=utf8Length(needle),replacementBytes=utf8Length(replacement);
    let count=0;
    if(needle==="")count=scalarCount(value)+1;
    else for(let at=0;;){const index=value.indexOf(needle,at);if(index<0)break;count++;at=index+needle.length}
    const len=owner.bytes+count*(replacementBytes-needleBytes);
    fitNew(len); // before expansion; replacement callback treats $ sequences literally.
    const pattern=needle===""?/(?:)/gu:needle;
    return makeText(value.replaceAll(pattern,()=>replacement),len)
  }
  // Strict bounded query on borrowed Text. Numeric lexemes, not JS rounded
  // Numbers, are the authority for signed Int. No persistent JSON owner.
  const JSON_LIMIT=65536,JSON_PATH=256;
  const jsonFault=()=>{throw new Error("TERN-R0505: invalid JSON document, path, type or limit")};
  class JsonNumber {
    constructor(raw){
      this.raw=raw;this.value=Number(raw);
      if(!Number.isFinite(this.value))jsonFault()
    }
  }
  function validUnicode(value){
    for(let i=0;i<value.length;i++){
      const c=value.charCodeAt(i);
      if(c>=0xd800&&c<=0xdbff){const d=value.charCodeAt(++i);if(!(d>=0xdc00&&d<=0xdfff))return false}
      else if(c>=0xdc00&&c<=0xdfff)return false
    }
    return true
  }
  function parseJsonText(owner){
    if(owner.bytes>JSON_LIMIT)jsonFault();
    const text=owner.value;
    let i=0,nodes=8192;
    const ws=()=>{while(i<text.length&&" \t\r\n".includes(text[i]))i++};
    function string(){
      if(text[i++]!=='"')jsonFault();
      const start=i-1;
      while(i<text.length){
        const c=text[i++];
        if(c==='"'){
          let s;try{s=JSON.parse(text.slice(start,i))}catch{jsonFault()}
          if(!validUnicode(s))jsonFault();return s
        }
        if(c==="\\"){if(i===text.length)jsonFault();i++}
        else if(c.charCodeAt(0)<32)jsonFault()
      }
      jsonFault()
    }
    function value(depth){
      if(depth>32||--nodes<0)jsonFault();
      ws();
      if(text[i]==='"')return string();
      if(text[i]==="{"){
        i++;ws();const out=Object.create(null);let fields=0;
        if(text[i]==="}"){i++;return out}
        while(true){
          ws();const key=string();if(++fields>128||Object.hasOwn(out,key))jsonFault();
          ws();if(text[i++]!==":")jsonFault();
          out[key]=value(depth+1);ws();
          if(text[i]==="}"){i++;return out}
          if(text[i++]!==",")jsonFault()
        }
      }
      if(text[i]==="["){
        i++;ws();const out=[];
        if(text[i]==="]"){i++;return out}
        while(true){
          if(out.length>=1024)jsonFault();
          out.push(value(depth+1));ws();
          if(text[i]==="]"){i++;return out}
          if(text[i++]!==",")jsonFault()
        }
      }
      for(const [token,v] of [["true",true],["false",false],["null",null]]){
        if(text.startsWith(token,i)){i+=token.length;return v}
      }
      const match=/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?/.exec(text.slice(i));
      if(!match)jsonFault();
      i+=match[0].length;return new JsonNumber(match[0])
    }
    const out=value(0);ws();if(i!==text.length)jsonFault();return out
  }
  function jsonPath(ptr){
    // Wasm i32 pointer (not a Number-coercible i64 or fractional address).
    if(!Number.isInteger(ptr)||ptr< -2147483648||ptr>2147483647)jsonFault();
    let path;try{path=str(ptr,JSON_PATH)}catch{jsonFault()}
    if(path==="")return [];
    if(!path.startsWith("/"))jsonFault();
    const parts=path.slice(1).split("/");
    if(parts.length>16)jsonFault();
    return parts.map(p=>{
      if(/~(?![01])/.test(p))jsonFault();
      return p.replace(/~[01]/g,m=>m==="~0"?"~":"/")
    })
  }
  const JSON_MISSING=Symbol("missing");
  function jsonLocate(root,parts){
    let v=root;
    for(const key of parts){
      if(Array.isArray(v)){
        if(!/^(0|[1-9][0-9]{0,19})$/.test(key))jsonFault();
        const i=BigInt(key);if(i>18446744073709551615n)jsonFault();
        if(i>=BigInt(v.length))return JSON_MISSING;
        v=v[Number(i)]
      }else if(v!==null&&typeof v==="object"&&Object.getPrototypeOf(v)===null){
        if(!Object.hasOwn(v,key))return JSON_MISSING;
        v=v[key]
      }else return JSON_MISSING
    }
    return v
  }
  function jsonImport(arity,fn){
    return (...args)=>{
      textGuard();
      if(args.length!==arity)jsonFault();
      // Never turn an invalid or stale Text owner into a successful false.
      const owner=textOwner(args[0]);
      return fn(owner,...args.slice(1))
    }
  }
  function jsonProject(owner,ptr,fn){
    const path=jsonPath(ptr),value=jsonLocate(parseJsonText(owner),path);
    if(value===JSON_MISSING)jsonFault();
    return fn(value)
  }
  function jsonText(value){
    if(typeof value!=="string"||value.includes("\0"))jsonFault();
    let n;try{n=utf8Length(value,JSON_LIMIT)}catch{jsonFault()}
    return makeText(value,n)
  }
  const jsonImports={
    tern_json_valid:jsonImport(1,owner=>{try{parseJsonText(owner);return 1}catch{return 0}}),
    tern_json_exists:jsonImport(2,(owner,ptr)=>Number(jsonLocate(parseJsonText(owner),jsonPath(ptr))!==JSON_MISSING)),
    tern_json_is_null:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,v=>Number(v===null))),
    tern_json_get_int:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,v=>{
      if(!(v instanceof JsonNumber)||v.raw==="-0"||!(/^-?(0|[1-9][0-9]{0,18})$/).test(v.raw))jsonFault();
      const x=BigInt(v.raw);
      if(x< -9223372036854775808n||x>9223372036854775807n)jsonFault();
      return x
    })),
    tern_json_get_float:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,v=>{
      if(!(v instanceof JsonNumber))jsonFault();return v.value
    })),
    tern_json_get_bool:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,v=>{
      if(typeof v!=="boolean")jsonFault();return Number(v)
    })),
    tern_json_get_text:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,jsonText)),
    tern_json_size:jsonImport(2,(owner,ptr)=>jsonProject(owner,ptr,v=>{
      if(Array.isArray(v))return BigInt(v.length);
      if(v!==null&&typeof v==="object"&&Object.getPrototypeOf(v)===null)return BigInt(Object.keys(v).length);
      jsonFault()
    })),
    tern_json_quote:jsonImport(1,owner=>{
      if(owner.bytes>JSON_LIMIT)jsonFault();
      return jsonText(JSON.stringify(owner.value))
    })
  };
  // Separate list arena: negative opaque IDs never overlap positive Text IDs.
  // BigInt64Array stores signed i64 exactly; reserved capacity, not JS RSS,
  // is charged before allocation. Temporary old/new buffers may coexist.
  const lists=new Map(),MAX_LIST=131072,MAX_LIST_CAPACITY=8388608,MAX_LIST_LIVE=1024;
  const I64_MIN=-9223372036854775808n,I64_MAX=9223372036854775807n;
  let listSeq=0n,listCapacity=0;
  const listFault=message=>{throw new Error("TERN-R0502: "+message)};
  function listGuard(){if(disposed||!executing)listFault("List outside live invocation")}
  function listI64(v){if(typeof v!=="bigint"||v<I64_MIN||v>I64_MAX)listFault("invalid signed Int ABI");return v}
  function listImport(arity,fn){
    return (...args)=>{
      listGuard();
      if(args.length!==arity)listFault("invalid List ABI arity");
      for(const arg of args)listI64(arg);
      return fn(...args)
    }
  }
  function listKind(kind){if(kind!==0n&&kind!==1n&&kind!==2n)listFault("invalid List element kind")}
  function listValue(kind,value){listKind(kind);if(kind===2n&&value!==0n&&value!==1n)listFault("invalid Bool list word")}
  function listOwner(id,kind=0n){
    listGuard();listKind(kind);
    const owner=lists.get(id);
    if(typeof id!=="bigint"||!owner||owner.kind!==kind)listFault("invalid or released List handle or element kind mismatch");
    return owner
  }
  function listBudget(total,capacity){
    if(!Number.isSafeInteger(capacity)||capacity<0||capacity>MAX_LIST||total>MAX_LIST_CAPACITY)
      listFault("List capacity budget exceeded");
  }
  function listBuffer(capacity){
    try{return new BigInt64Array(capacity)}catch{listFault("list allocation failed")}
  }
  function listNew(source=null,kind=0n){
    listGuard();listKind(kind);
    const n=source===null?0:source.len;
    if(lists.size>=MAX_LIST_LIVE)listFault("too many live List owners");
    if(listSeq===I64_MIN)listFault("list handle space exhausted");
    listBudget(listCapacity+n,n);
    const data=listBuffer(n);
    if(source!==null)data.set(source.data.subarray(0,n));
    const id=--listSeq;
    lists.set(id,{data,len:n,kind});listCapacity+=data.length;
    return id
  }
  function listIndex(i,len){
    if(i<0n||i>=BigInt(len))listFault("List index out of bounds");
    return Number(i)
  }
  function listPush(id,value,kind=0n){
    listValue(kind,value);
    const owner=listOwner(id,kind);
    if(owner.len>=MAX_LIST)listFault("List length limit exceeded");
    if(owner.len===owner.data.length){
      const old=owner.data.length,capacity=Math.min(MAX_LIST,Math.max(4,old*2));
      const total=listCapacity-old+capacity;
      listBudget(total,capacity);
      const data=listBuffer(capacity);data.set(owner.data.subarray(0,owner.len));
      owner.data=data;listCapacity=total;
    }
    owner.data[owner.len++]=value
  }
  function listGet(kind,id,i){
    const owner=listOwner(id,kind);return owner.data[listIndex(i,owner.len)]
  }
  function listSet(kind,id,i,value){
    listValue(kind,value);
    const owner=listOwner(id,kind);owner.data[listIndex(i,owner.len)]=value
  }
  function listPop(kind,id){
    const owner=listOwner(id,kind);
    if(owner.len===0)listFault("cannot pop empty List");
    const value=owner.data[--owner.len];owner.data[owner.len]=0n;return value
  }
  function listClear(kind,id){
    const owner=listOwner(id,kind),old=owner.data.length;
    owner.data=listBuffer(0);owner.len=0;listCapacity-=old
  }
  function listDrop(kind,id){
    listKind(kind);if(id===0n)return;
    const owner=listOwner(id,kind);lists.delete(id);listCapacity-=owner.data.length
  }
  function close(){
    if(disposed)return;disposed=true;owners.clear();textBytes=0;lists.clear();listCapacity=0;
    for(const e of pending.values()){clearTimeout(e.timer);e.controller.abort()}
    pending.clear();active=null;for(const cleanup of cleanups.splice(0))cleanup.drop();signals.clear();bindingCount=0;
    for(const node of created.splice(0).reverse())node.remove();
  }
  function invoke(fn,...args){
    if(disposed||executing)throw new Error("TernScript instance disposed or reentrant");
    executing=true;
    try{
      const result=fn(...args);
      // Compiler has no persistent heap owner state: every owner must be
      // consumed or released at this synchronous export boundary.
      if(owners.size!==0)textFault("Text owner escaped invocation");
      if(lists.size!==0)listFault("List owner escaped invocation");
      return result
    }catch(e){if(usesHeap||owners.size!==0||lists.size!==0)close();throw e}
    finally{executing=false}
  }
  const grant=()=>{if(disposed || readingEventMeta || !uiRoot || !uiRoot.ownerDocument) throw new Error("TERN-R0201: UI capability not granted or disposed");};
  const keyFor=p=>{grant();const key=str(p);if(!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(key))throw new Error("TERN-R0204: invalid state key");return key;};
  const signal=p=>{const key=keyFor(p);if(!signals.has(key))throw new Error("TERN-R0204: unknown state");return signals.get(key);};
  const tags=new Set(["div","p","span","h1","h2","h3","button","ul","li","label","section","main","article","header","footer","output"]);
  const element = (p) => {
    grant();
    const id=str(p);
    const node=uiRoot.ownerDocument.getElementById(id);
    if (!node || !uiRoot.contains(node)) throw new Error("TERN-R0202: element outside UI root");
    return node;
  };
  // Listeners are owned registrations. Removed, disposed, or reparented
  // nodes cannot call back into Wasm. Context is copied at registration,
  // never read from mutable DOM attributes or an Event object.
  function registerClick(node,dispatch,args){
    if(cleanups.length>=256)throw new Error("TERN-R0205: event limit");
    let live=true;
    const fn=()=>{if(!live||disposed||!uiRoot.contains(node))return;try{invoke(dispatch,...args)}catch(e){onError(e)}};
    node.addEventListener("click",fn)
    cleanups.push({node,drop(){live=false;node.removeEventListener("click",fn)}})
  }
  function uiContextClick(...args){
    grant();
    if(!executing||args.length!==3||!Number.isInteger(args[0])||args[0]<-2147483648||args[0]>2147483647||
       !Number.isInteger(args[1])||args[1]<0||args[1]>=intEventCount||
       typeof args[2]!=="bigint"||args[2]<-9223372036854775808n||args[2]>9223372036854775807n)
      throw new Error("TERN-R0205: invalid context click ABI");
    const [p,id,context]=args;
    if(!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(str(p,64)))throw new Error("TERN-R0205: invalid UI element id");
    registerClick(element(p),instance.exports.tern_event_int,[id,context])
  }
  function uiRemove(...args){
    grant();
    if(!executing||args.length!==1||!Number.isInteger(args[0])||args[0]<-2147483648||args[0]>2147483647)
      throw new Error("TERN-R0205: invalid remove ABI");
    if(!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(str(args[0],64)))throw new Error("TERN-R0205: invalid UI element id");
    const root=element(args[0]),owned=new Set(created),subtree=new Set(),todo=[root];
    // Validate the complete subtree before any mutation. Caller-owned
    // root/children may not be deleted, including DOM injected later.
    while(todo.length){
      const node=todo.pop();
      if(!owned.has(node)||subtree.has(node)||subtree.size>=256)
        throw new Error("TERN-R0205: remove requires an entirely generated subtree");
      subtree.add(node);
      if(node.children.length>256-subtree.size)throw new Error("TERN-R0205: remove subtree limit");
      for(const child of node.children)todo.push(child)
    }
    for(let i=cleanups.length-1;i>=0;i--){
      if(subtree.has(cleanups[i].node)){cleanups[i].drop();cleanups.splice(i,1)}
    }
    for(const signal of signals.values()){
      for(const node of subtree){if(signal.nodes.delete(node))bindingCount--}
    }
    for(let i=created.length-1;i>=0;i--)if(subtree.has(created[i]))created.splice(i,1)
    root.remove()
    // Signal keys are explicitly owned by the application instance, not
    // implicitly tied to DOM nodes; they remain usable after remount.
  }
  // Only explicit, bounded class tokens; no arbitrary CSS/HTML, selector,
  // attribute name, or URL can be supplied. Validate fully before mutation.
  function uiClasses(...args){
    grant();
    if(!executing||args.length!==2||args.some(p=>!Number.isInteger(p)||p< -2147483648||p>2147483647))throw new Error("TERN-R0205: invalid class ABI");
    const [idPtr,classPtr]=args;
    const id=str(idPtr,64);
    const classes=str(classPtr,512);
    if(/[^A-Za-z0-9_.-]/.test(id)||!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(id))throw new Error("TERN-R0205: invalid class target");
    const tokens=classes===""?[]:classes.split(" ");
    if(/[^\x20-\x7e]/.test(classes)||tokens.length>32||new Set(tokens).size!==tokens.length||tokens.some(t=>!/^[A-Za-z0-9_-][A-Za-z0-9_.:/%\-]{0,63}$/.test(t)))throw new Error("TERN-R0205: invalid CSS class tokens");
    const node=element(idPtr);
    node.setAttribute("class",classes);
  }
  // Contract metadata is compiler-embedded, but the operator grants the route
  // independently. No TernScript-provided URL, request pointer retained across await,
  // or arbitrary JS callback can cross the host boundary.
  const apiSites=new Map(),pending=new Map();
  let client=null,active=null,tokenSeq=0;
  const own=(o,k)=>Object.prototype.hasOwnProperty.call(o,k);
  const canonical=v=>v===null||typeof v!=="object"?JSON.stringify(v):
    Array.isArray(v)?"["+v.map(canonical).join(",")+"]":"{"+Object.keys(v).sort().map(k=>JSON.stringify(k)+":"+canonical(v[k])).join(",")+"}";
  const endpointOnly=e=>({method:e.method,path:e.path,status:e.status,requestBody:e.requestBody,response:e.response,pathParameters:e.pathParameters,...(Object.hasOwn(e,"transport")?{transport:e.transport}:{})});
  // Runtime layout is independently derived from the operator's contract.
  // Zero-inactive Option/Result payloads have fixed positions, never pointers.
  function wire(s,depth=0){
    if(!s||depth>12)throw new Error("Invalid wire schema")
    let w
    function tagged(v,key){
      if(v?.type!=="object"||v.additionalProperties!==false||v.required?.length!==1||v.required[0]!==key||Object.keys(v.properties??{}).length!==1||!own(v.properties,key))throw new Error("Invalid tagged schema");
      return wire(v.properties[key],depth+1)
    }
    if(s.anyOf){
      if(s.anyOf.length!==2||s.anyOf[1]?.type!=="null")throw new Error("Invalid optional schema")
      const child=wire(s.anyOf[0],depth+1);w={kind:"Option",child,count:1+child.count,nodes:1+child.nodes}
    }else if(s.oneOf){
      if(s.oneOf.length!==2)throw new Error("Invalid result schema")
      const a=tagged(s.oneOf[0],"ok"),b=tagged(s.oneOf[1],"err")
      w={kind:"Result",a,b,count:1+a.count+b.count,nodes:1+a.nodes+b.nodes}
    }else if(s.type==="integer"){w={kind:"Int",count:1,nodes:1}}
    else if(s.type==="number"){w={kind:"Float",count:1,nodes:1}}
    else if(s.type==="boolean"){w={kind:"Bool",count:1,nodes:1}}
    else if(s.type==="array"){
      if(!Number.isInteger(s.minItems)||s.minItems!==s.maxItems||s.minItems<0||s.minItems>1024)throw new Error("Invalid fixed array schema")
      const child=wire(s.items,depth+1),len=s.minItems
      w={kind:"Array",child,len,count:len*child.count,nodes:1+Math.max(1,len)*child.nodes}
    }else if(s.type==="object"){
      if(s.additionalProperties!==false||!Array.isArray(s.required)||s.required.length>128||new Set(s.required).size!==s.required.length||Object.keys(s.properties??{}).length!==s.required.length)throw new Error("Invalid record schema")
      const fields=s.required.map(k=>{if(typeof k!=="string"||!own(s.properties,k))throw new Error("Invalid field");return [k,wire(s.properties[k],depth+1)]})
      w={kind:"Record",fields,count:fields.reduce((n,[,f])=>n+f.count,0),nodes:1+fields.reduce((n,[,f])=>n+f.nodes,0)}
    }else throw new Error("Unsupported wire type")
    if(w.count>8192||w.nodes>8192)throw new Error("Wire budget")
    return w
  }
  function initApi() {
    if(!apiGrant||typeof apiGrant.clientFactory!=="function"||apiGrant.contract?.schemaVersion!==1||!Array.isArray(apiGrant.contract.endpoints)||!apiGrant.aliases)
      throw new Error("TERN-R0601: explicit API contract grant required");
    const base=new URL(apiGrant.origin);
    if(!["http:","https:"].includes(base.protocol)||base.username||base.password||base.pathname!=="/"||base.search||base.hash||
      (typeof globalThis.location!=="undefined"&&globalThis.location.origin!==base.origin))throw new Error("TERN-R0601: API origin must be explicit and same-origin");
    const serializedGrant=JSON.stringify(apiGrant.contract);
    if(serializedGrant.length>65536)throw new Error("TERN-R0601: operator contract too large");
    const grantedContract=JSON.parse(serializedGrant);
    const meta=JSON.parse(str(instance.exports.tern_api_meta(),65536));
    if(![2,3].includes(meta.schemaVersion)||!Array.isArray(meta.sites)||meta.sites.length===0||meta.sites.length>64)throw new Error("TERN-R0601: invalid embedded API metadata");
    for(const site of meta.sites){
      if(!Number.isInteger(site.site)||site.site<0||site.site>2147483647||apiSites.has(site.site)||typeof site.alias!=="string"||!(/^[A-Za-z][A-Za-z0-9_-]{0,63}$/).test(site.alias)||!own(apiGrant.aliases,site.alias)||!Number.isInteger(site.requestWords)||!Number.isInteger(site.responseWords))
        throw new Error("TERN-R0601: API site not granted");
      const index=apiGrant.aliases[site.alias],e=grantedContract.endpoints[index];
      if(e && Object.hasOwn(e,"transport") && (e.transport!=="https"||base.protocol!=="https:"))throw new Error("TERN-R0601: HTTPS contract requires HTTPS origin");
      if(e && Object.hasOwn(e,"authentication"))throw new Error("TERN-R0601: operator authentication cannot be exposed to Wasm");
      if(!Number.isInteger(index)||!e||canonical(endpointOnly(e))!==canonical(site.endpoint)||!["GET","POST"].includes(e.method))
        throw new Error("TERN-R0601: operator contract differs from compiled API");
      const transport=meta.schemaVersion===2?"words":site.transport;
      if(meta.schemaVersion===2&&Object.hasOwn(site,"transport"))throw new Error("TERN-R0601: ambiguous transport");
      if(transport==="text"){
        const request=e.method==="POST"?{type:"object",properties:{text:{type:"string"}},required:["text"],additionalProperties:false}:null;
        if(canonical(e.requestBody)!==canonical(request)||canonical(e.response)!==canonical({type:"string"})||site.requestWords!==0||site.responseWords!==0)
          throw new Error("TERN-R0601: Text contract shape mismatch");
        apiSites.set(site.site,{...site,index,transport,post:e.method==="POST",request:null,response:null});
      }else if(transport==="words"){
        const request=e.method==="POST"?wire(e.requestBody):null,response=wire(e.response)
        if((e.method==="POST"&&request.kind!=="Record")||(e.method==="GET"&&e.requestBody!==null)||
           (request?.count??0)!==site.requestWords||response.count!==site.responseWords)throw new Error("TERN-R0601: wire word layout mismatch");
        apiSites.set(site.site,{...site,index,transport,request,response});
      }else throw new Error("TERN-R0601: unsupported API transport");
    }
    client=apiGrant.clientFactory(grantedContract,base.origin,apiGrant.fetchImpl??globalThis.fetch);
  }
  const scratch=new DataView(new ArrayBuffer(8));
  function fromWord(type,word){
    if(type==="Int"){const n=Number(word);if(!Number.isSafeInteger(n))throw new Error("Unsafe JS Int");return n}
    if(type==="Bool"){if(word!==0n&&word!==1n)throw new Error("Invalid Bool");return word===1n}
    scratch.setBigInt64(0,word,true);const n=scratch.getFloat64(0,true);if(!Number.isFinite(n))throw new Error("Nonfinite Float");return n
  }
  function toWord(type,value){
    if(type==="Int"){if(!Number.isSafeInteger(value))throw new Error("Unsafe JS Int");return BigInt(value)}
    if(type==="Bool"){if(typeof value!=="boolean")throw new Error("Invalid Bool");return value?1n:0n}
    if(typeof value!=="number"||!Number.isFinite(value))throw new Error("Nonfinite Float");
    scratch.setFloat64(0,value,true);return scratch.getBigInt64(0,true)
  }
  function zeros(out,n){for(let i=0;i<n;i++)out.push(0n)}
  function unpack(w,view,state){
    function read(){if(state.at>=state.limit)throw new Error("Wire underflow");return view.getBigInt64(state.offset+8*state.at++,true)}
    function skip(n){for(let i=0;i<n;i++)if(read()!==0n)throw new Error("Nonzero inactive wire payload")}
    switch(w.kind){
      case "Record":return Object.fromEntries(w.fields.map(([k,c])=>[k,unpack(c,view,state)]))
      case "Array":return Array.from({length:w.len},()=>unpack(w.child,view,state))
      case "Option":{const tag=read();if(tag===0n){skip(w.child.count);return null}if(tag!==1n)throw new Error("Invalid option tag");return unpack(w.child,view,state)}
      case "Result":{const tag=read();if(tag===1n){const v=unpack(w.a,view,state);skip(w.b.count);return {ok:v}}if(tag!==0n)throw new Error("Invalid result tag");skip(w.a.count);return {err:unpack(w.b,view,state)}}
      default:return fromWord(w.kind,read())
    }
  }
  function pack(w,v,out){
    switch(w.kind){
      case "Record":{
        if(v===null||typeof v!=="object"||Array.isArray(v)||Object.keys(v).length!==w.fields.length)throw new Error("Invalid record")
        for(const [k,c] of w.fields){if(!own(v,k))throw new Error("Missing field");pack(c,v[k],out)}
        break
      }
      case "Array":
        if(!Array.isArray(v)||v.length!==w.len)throw new Error("Invalid array")
        for(let i=0;i<v.length;i++){if(!own(v,i))throw new Error("Sparse array");pack(w.child,v[i],out)}break
      case "Option":
        if(v===null){out.push(0n);zeros(out,w.child.count)}
        else{out.push(1n);pack(w.child,v,out)}break
      case "Result":
        if(v===null||typeof v!=="object"||Array.isArray(v)||Object.keys(v).length!==1)throw new Error("Invalid result")
        if(own(v,"ok")){out.push(1n);pack(w.a,v.ok,out);zeros(out,w.b.count)}
        else if(own(v,"err")){out.push(0n);zeros(out,w.a.count);pack(w.b,v.err,out)}
        else throw new Error("Invalid result tag")
        break
      default:out.push(toWord(w.kind,v))
    }
  }
  function finish(entry,status,value){
    if(disposed||pending.get(entry.site.alias)!==entry)return;
    pending.delete(entry.site.alias);clearTimeout(entry.timer);
    if(entry.site.transport==="text"){
      let text="",n=0;
      if(status===0){
        try{
          n=utf8Length(value,65536);
          // Also validate the fully encoded JSON budget, even for a mock client.
          utf8Length(JSON.stringify(value),65536);
          text=value
        }catch{status=1;n=0}
      }
      active={token:entry.token,site:entry.site.site,transport:"text",text,n,taken:false}
    }else{
      let words=Array(entry.site.response.count).fill(0n);
      if(status===0){
        try{const packed=[];pack(entry.site.response,value,packed);if(packed.length!==words.length)throw new Error("Wire length mismatch");words=packed}
        catch{status=1}
      }
      active={token:entry.token,site:entry.site.site,transport:"words",words};
    }
    try{
      invoke(instance.exports.tern_api_complete,entry.site.site,entry.token,BigInt(status));
      if(active?.transport==="text"&&!active.taken){close();throw new Error("TERN-R0602: Text completion not consumed")}
    }
    catch(e){onError(e)}
    finally{active=null}
  }
  function startApi(siteId,id,ptr,count){
    if(disposed||!ran||!executing||!client||!apiSites.has(siteId))throw new Error("TERN-R0601: API not granted");
    const site=apiSites.get(siteId);
    if(site.transport!=="words")throw new Error("TERN-R0601: wrong API transport");
    if(pending.has(site.alias)||pending.size>=8)return 1n;
    let body;
    try{
      if(id<0n||count!==(site.request?.count??0))throw new Error("Invalid request");
      if(site.request){
        const offset=ptr>>>0,buf=instance.exports.memory.buffer;
        if(offset+count*8>buf.byteLength)throw new Error("Invalid request buffer");
        const view=new DataView(buf),state={offset,at:0,limit:count};
        body=unpack(site.request,view,state);
        if(state.at!==count)throw new Error("Wire length mismatch");
      }
    }catch{return 2n}
    return dispatchApi(site,id,body)
  }
  function startTextApi(siteId,id,handle){
    if(disposed||!ran||!executing||!client||!apiSites.has(siteId))throw new Error("TERN-R0601: API not granted");
    const site=apiSites.get(siteId);
    if(site.transport!=="text")throw new Error("TERN-R0601: wrong API transport");
    if(pending.has(site.alias)||pending.size>=8)return 1n;
    if(id<0n||(!site.post&&handle!==0n))return 2n;
    let body;
    if(site.post){
      // Resolve live handle synchronously, snapshot immutable JS string only.
      // No owner ID or Wasm pointer reaches a future Promise.
      const value=textOwner(handle);
      if(value.bytes>16384)return 2n;
      body={text:value.value};
      try{utf8Length(JSON.stringify(body),16384)}catch{return 2n}
    }
    return dispatchApi(site,id,body)
  }
  function dispatchApi(site,id,body){
    if(tokenSeq>=2147483647)throw new Error("TERN-R0601: API token space exhausted");
    const entry={site,token:++tokenSeq,controller:new AbortController(),cancelled:false};
    pending.set(site.alias,entry);
    entry.timer=setTimeout(()=>{entry.controller.abort();finish(entry,3)},5000);
    // Always defer network/completion even if a host mock returns immediately.
    Promise.resolve().then(()=>{
      if(disposed||entry.cancelled||pending.get(site.alias)!==entry)throw new Error("Cancelled before send");
      return client.call(site.index,id,body,entry.controller.signal)
    }).then(
      value=>finish(entry,entry.cancelled?2:0,value),
      ()=>finish(entry,entry.cancelled?2:1));
    return 0n;
  }
  function cancelApi(){
    if(disposed||!client)throw new Error("TERN-R0601: API not granted");
    const entries=[...pending.values()].filter(e=>!e.cancelled);
    for(const e of entries){e.cancelled=true;clearTimeout(e.timer);e.controller.abort();queueMicrotask(()=>finish(e,2))}
    return BigInt(entries.length)
  }
  const env = {
    tern_list_list:listImport(0,()=>listNew()),
    tern_list_clone:listImport(1,id=>listNew(listOwner(id))),
    tern_list_len:listImport(1,id=>BigInt(listOwner(id).len)),
    tern_list_get:listImport(2,(id,i)=>listGet(0n,id,i)),
    tern_list_set:listImport(3,(id,i,value)=>listSet(0n,id,i,value)),
    tern_list_push:listImport(2,(id,value)=>listPush(id,value)),
    tern_list_pop:listImport(1,id=>listPop(0n,id)),
    tern_list_clear:listImport(1,id=>listClear(0n,id)),
    tern_list_live:listImport(0,()=>BigInt(lists.size)),
    tern_list_drop:listImport(1,id=>listDrop(0n,id)),
    tern_list_typed_list:listImport(1,kind=>listNew(null,kind)),
    tern_list_typed_clone:listImport(2,(kind,id)=>listNew(listOwner(id,kind),kind)),
    tern_list_typed_len:listImport(2,(kind,id)=>BigInt(listOwner(id,kind).len)),
    tern_list_typed_get:listImport(3,listGet),
    tern_list_typed_set:listImport(4,listSet),
    tern_list_typed_push:listImport(3,(kind,id,value)=>listPush(id,value,kind)),
    tern_list_typed_pop:listImport(2,listPop),
    tern_list_typed_clear:listImport(2,listClear),
    tern_list_typed_drop:listImport(2,listDrop),
    ...jsonImports,
    tern_text_new:p=>{const v=textStatic(p);return makeText(v)},
    tern_text_from_int:conversion(n=>makeText(n.toString())),
    tern_text_from_bool:conversion(n=>{if(n!==0n&&n!==1n)textFault("invalid Bool conversion word");return makeText(n===0n?"false":"true")}),
    tern_text_parse_int_valid:conversion(id=>parseTextInt(textOwner(id).value)===null?0n:1n),
    tern_text_parse_int_value:conversion(id=>parseTextInt(textOwner(id).value)??0n),
    tern_text_parse_float_valid:conversion(id=>parseTextFloat(textOwner(id).value)===null?0n:1n),
    tern_text_parse_float_value:conversion(id=>parseTextFloat(textOwner(id).value)??0),
    tern_text_parse_bool_word:conversion(id=>{const s=textOwner(id).value;return s==="false"?0n:s==="true"?1n:2n}),
    tern_text_trim:conversion(id=>makeText(trimTextAscii(textOwner(id).value))),
    tern_text_clone:id=>{const v=textOwner(id);return makeText(v.value,v.bytes)},
    tern_text_bytes:id=>BigInt(textOwner(id).bytes),
    tern_text_chars:id=>BigInt(scalarCount(textOwner(id).value)),
    tern_text_equals:(id,p)=>Number(textOwner(id).value===textStatic(p)),
    tern_text_contains:(id,p)=>Number(textOwner(id).value.includes(textStatic(p))),
    tern_text_find:(id,p)=>{const v=textOwner(id).value,at=v.indexOf(textStatic(p));return at<0?-1n:BigInt(scalarCount(v.slice(0,at)))},
    tern_text_append:(id,p)=>{const v=textStatic(p);appendOwner(id,v,utf8Length(v))},
    tern_text_append_text:(id,other)=>{const v=textOwner(other);appendOwner(id,v.value,v.bytes)},
    tern_text_slice:sliceText,
    tern_text_concat:(left,right)=>{
      const a=textOwner(left),b=textOwner(right),n=a.bytes+b.bytes;fitNew(n);
      return makeText(a.value+b.value,n)
    },
    tern_text_replace:replaceText,
    tern_text_print:id=>write(textOwner(id).value+"\n"),
    tern_text_live:()=>{textGuard();return BigInt(owners.size)},
    tern_text_drop:id=>{
      textGuard();if(id===0n)return;
      const value=textOwner(id);owners.delete(id);textBytes-=value.bytes
    },
    tern_ui_input_text:(parentPtr,idPtr,valuePtr)=>{
      const parent=element(parentPtr),id=str(idPtr),value=str(valuePtr,DOM_TEXT);
      utf8Length(value,DOM_TEXT);
      if(/[\r\n]/.test(value)||!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(id)||created.length>=256||uiRoot.ownerDocument.getElementById(id))throw new Error("TERN-R0205: invalid text input");
      const node=uiRoot.ownerDocument.createElement("input");
      node.id=id;node.type="text";node.maxLength=DOM_TEXT;node.value=value;
      parent.appendChild(node);created.push(node)
    },
    tern_ui_read_text:p=>{
      const node=element(p);
      if(String(node.tagName).toLowerCase()!=="input"||node.type!=="text")throw new Error("TERN-R0203: text input element required");
      const value=node.value,n=utf8Length(value,DOM_TEXT);
      if(/[\r\n]/.test(value))throw new Error("TERN-R0203: invalid single-line text input");
      return makeText(value,n)
    },
    tern_ui_set_text_owned:(p,id)=>{
      const node=element(p),value=textOwner(id);
      if(value.bytes>65536)throw new Error("TERN-R0205: display text too large");
      node.textContent=value.value
    },
    tern_api_start:startApi,
    tern_api_text_start:startTextApi,
    tern_api_take_text:(site,token)=>{
      textGuard();
      if(!active||active.transport!=="text"||active.site!==site||active.token!==token||active.taken)
        throw new Error("TERN-R0602: invalid or reused Text completion token");
      active.taken=true;
      const result=makeText(active.text,active.n);
      active.text="";active.n=0;return result
    },
    tern_api_cancel:cancelApi,
    tern_api_get_word:(token,index)=>{
      if(!active||active.transport!=="words"||active.token!==token||!Number.isInteger(index)||index<0||index>=active.words.length)throw new Error("TERN-R0602: invalid completion token or field");
      return active.words[index]
    },
    tern_ui_input:(parentPtr,idPtr,value)=>{
      const parent=element(parentPtr),id=str(idPtr);
      if(!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(id)||created.length>=256||uiRoot.ownerDocument.getElementById(id))throw new Error("TERN-R0205: invalid input");
      const node=uiRoot.ownerDocument.createElement("input");
      node.id=id;node.type="number";node.step="1";node.value=value.toString();
      parent.appendChild(node);created.push(node)
    },
    tern_ui_input_int:p=>{
      const node=element(p);
      if(String(node.tagName).toLowerCase()!=="input")throw new Error("TERN-R0203: input element required");
      const v=node.value;if(typeof v!=="string"||!(/^-?(?:0|[1-9][0-9]{0,18})$/).test(v))throw new Error("TERN-R0203: invalid Int input");
      const x=BigInt(v);if(x < -9223372036854775808n || x > 9223372036854775807n)throw new Error("TERN-R0203: input range");return x
    },
    tern_ui_enabled:(p,enabled)=>{
      const node=element(p);
      if(!["button","input"].includes(String(node.tagName).toLowerCase())||![0,1].includes(enabled))throw new Error("TERN-R0205: invalid enabled target");
      node.disabled=!enabled
    },
    tern_ui_create: (parentPtr,tagPtr,idPtr,textPtr)=>{
      const parent=element(parentPtr),tag=str(tagPtr),id=str(idPtr),text=str(textPtr);
      if(!tags.has(tag)||!/^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(id)||text.length>65536)throw new Error("TERN-R0205: invalid component element");
      if(created.length>=256||uiRoot.ownerDocument.getElementById(id))throw new Error("TERN-R0205: duplicate element id or component limit");
      const node=uiRoot.ownerDocument.createElement(tag);
      node.id=id;if(tag==="button")node.type="button";node.textContent=text;
      parent.appendChild(node);created.push(node);
    },
    tern_ui_state_int:(p,v)=>{
      const key=keyFor(p);if(signals.has(key)||signals.size>=64)throw new Error("TERN-R0204: duplicate state or state limit");
      signals.set(key,{value:v,nodes:new Set()});
    },
    tern_ui_read_state:p=>signal(p).value,
    tern_ui_set_state:(p,v)=>{
      const s=signal(p);s.value=v;
      for(const node of s.nodes){if(uiRoot.contains(node))node.textContent=v.toString();else{s.nodes.delete(node);bindingCount--;}}
    },
    tern_ui_bind_int:(p,key)=>{
      const node=element(p), s=signal(key);
      if(!s.nodes.has(node)){if(bindingCount>=256)throw new Error("TERN-R0204: binding limit");s.nodes.add(node);bindingCount++;}
      node.textContent=s.value.toString();
    },
    tern_ui_set_classes:uiClasses,
    tern_ui_set_text: (p,text) => {element(p).textContent=str(text);},
    tern_ui_set_int: (p,v) => {element(p).textContent=v.toString();},
    tern_ui_get_int: p => {
      const value=element(p).textContent.trim();
      if(!/^-?[0-9]+$/.test(value)) throw new Error("TERN-R0203: element is not Int");
      const x=BigInt(value);
      if(x < -9223372036854775808n || x > 9223372036854775807n) throw new Error("TERN-R0203: Int out of range");
      return x;
    },
    tern_ui_on_click: (p,id) => {
      registerClick(element(p),instance.exports.tern_event,[id])
    },
    tern_ui_on_click_int:uiContextClick,
    tern_ui_remove:uiRemove,
    tern_print_i64: v => write(v.toString()),
    tern_print_f64: v => write(String(v)),
    tern_print_bool: v => write(v ? "true" : "false"),
    tern_print_str: p => write(str(p)),
    tern_print_newline: () => write("\n"),
    tern_strcmp: (a,b) => str(a) === str(b) ? 0 : 1,
    tern_assert_trap: () => { throw new Error("TERN-R0003: assertion failed"); },
    tern_bounds_trap: () => { throw new Error("TERN-R0002: array index out of bounds"); },
    tern_trap: () => { throw new Error("TERN-R0001: integer overflow or division by zero"); }
  };
  instance = await WebAssembly.instantiate(module, {env});
  if (!(instance.exports.memory instanceof WebAssembly.Memory) || typeof instance.exports.tern_main !== 'function')
    throw new Error("Invalid TernScript module exports");
  const usesContextClick=WebAssembly.Module.imports(module).some(i=>i.name==="tern_ui_on_click_int");
  if(usesContextClick){
    const count=instance.exports.tern_event_int_count,dispatch=instance.exports.tern_event_int;
    if(typeof count!=="function"||count.length!==0||typeof dispatch!=="function"||dispatch.length!==2)
      throw new Error("TERN-R0205: missing contextual event exports");
    // Compiler emits a pure constant function. This is a capability check,
    // not a general sandbox for arbitrary untrusted WebAssembly.
    readingEventMeta=true;
    try{intEventCount=count()}finally{readingEventMeta=false}
    if(!Number.isInteger(intEventCount)||intEventCount<1||intEventCount>256)
      throw new Error("TERN-R0205: invalid contextual event count")
  }
  const usesApi=WebAssembly.Module.imports(module).some(i=>i.name.startsWith("tern_api_"));
  if(usesApi){
    if(typeof instance.exports.tern_api_meta!=="function"||typeof instance.exports.tern_api_complete!=="function")throw new Error("TERN-R0601: missing API exports");
    initApi()
  }
  return { run: () => {if(disposed||ran)throw new Error("TernScript instance already run or disposed");ran=true;try{return invoke(instance.exports.tern_main)}catch(e){close();throw e}}, dispose: close };
}
