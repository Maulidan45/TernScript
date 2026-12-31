'use strict';
const vscode=require('vscode');
const {spawn}=require('child_process');
let client=null;
const pos=p=>new vscode.Position(p.line,p.character);
const range=r=>new vscode.Range(pos(r.start),pos(r.end));
class RpcClient {
  constructor(executable, root, diagnostics, output) {
    this.next=1;this.pending=new Map();this.buffer=Buffer.alloc(0);this.dead=false;
    this.proc=spawn(executable,['lsp'],{cwd:root?.fsPath,stdio:['pipe','pipe','pipe'],shell:false});
    this.proc.stdout.on('data',data=>this.data(data));
    this.proc.stdin.on('error',e=>this.die(e));
    this.proc.stderr.on('data',data=>output.append(data.toString()));
    this.proc.on('error',e=>this.die(e));
    this.proc.on('exit',(c)=>this.die(new Error('TernScript LSP exited: '+c)));
    this.diagnostics=diagnostics;
  }
  die(error){if(this.dead)return;this.dead=true;for(const p of this.pending.values()){clearTimeout(p.timer);p.reject(error);}this.pending.clear();}
  write(v){if(this.dead)throw Error('TernScript LSP unavailable');const body=Buffer.from(JSON.stringify(v));this.proc.stdin.write(Buffer.concat([Buffer.from('Content-Length: '+body.length+'\r\n\r\n'),body]));}
  request(method,params){return new Promise((resolve,reject)=>{
    const id=this.next++;const timer=setTimeout(()=>{this.pending.delete(id);reject(Error('TernScript LSP request timeout'));},10000);
    this.pending.set(id,{resolve,reject,timer});try{this.write({jsonrpc:'2.0',id,method,params});}catch(e){clearTimeout(timer);this.pending.delete(id);reject(e);}
  });}
  notify(method,params){if(!this.dead)this.write({jsonrpc:'2.0',method,params});}
  data(chunk){
    this.buffer=Buffer.concat([this.buffer,chunk]);if(this.buffer.length>4_000_000){this.die(Error('LSP buffer exceeded'));this.proc.kill();return;}
    while(true){const end=this.buffer.indexOf('\r\n\r\n');if(end<0)return;
      const header=this.buffer.subarray(0,end).toString('ascii');const m=/^Content-Length:\s*([0-9]+)$/im.exec(header);
      if(!m||+m[1]>2_000_000){this.die(Error('invalid LSP frame'));this.proc.kill();return;}
      const len=+m[1],offset=end+4;if(this.buffer.length<offset+len)return;
      let message;try{message=JSON.parse(this.buffer.subarray(offset,offset+len).toString('utf8'));}catch(e){this.die(e);this.proc.kill();return;}
      this.buffer=this.buffer.subarray(offset+len);
      if(Object.prototype.hasOwnProperty.call(message,'id')){const p=this.pending.get(message.id);if(p){this.pending.delete(message.id);clearTimeout(p.timer);if(message.error)p.reject(Error(message.error.message));else p.resolve(message.result);}}
      else if(message.method==='textDocument/publishDiagnostics'){
        const params=message.params;const uri=vscode.Uri.parse(params.uri);
        const open=vscode.workspace.textDocuments.find(d=>d.uri.toString()===params.uri);
        if(open&&params.version!=null&&open.version!==params.version)continue;
        this.diagnostics.set(uri,params.diagnostics.map(d=>{const diag=new vscode.Diagnostic(range(d.range),d.message,(d.severity||1)-1);diag.code=d.code;diag.source='TernScript';return diag;}));
      }
    }
  }
  async close(){if(!this.dead){try{await Promise.race([this.request('shutdown',null),new Promise(r=>setTimeout(r,1000))]);this.notify('exit');}catch(_){}finally{if(!this.dead)this.proc.kill();}}}
}
function activate(context){
  if (!vscode.workspace.isTrusted) {
    context.subscriptions.push(vscode.workspace.onDidGrantWorkspaceTrust(()=>activate(context)));
    return;
  }
  if (client) return;
  const diagnostics=vscode.languages.createDiagnosticCollection('ternscript');
  const output=vscode.window.createOutputChannel('TernScript');context.subscriptions.push(diagnostics,output);
  const roots=vscode.workspace.workspaceFolders||[];const first=roots[0]?.uri;
  const executable=vscode.workspace.getConfiguration('ternscript').get('path','ternscript');
  client=new RpcClient(executable,first,diagnostics,output);
  const opened=new Set();
  const ready=client.request('initialize',{processId:process.pid,rootUri:first?.toString()||null,workspaceFolders:roots.map(r=>({uri:r.uri.toString(),name:r.name})),capabilities:{}}).then(()=>client.notify('initialized',{}));
  ready.catch(e=>vscode.window.showErrorMessage('TernScript: '+e.message));
  const open=async doc=>{if(doc.languageId!=='ternscript'||doc.uri.scheme!=='file')return;await ready;const uri=doc.uri.toString();if(opened.has(uri))return;opened.add(uri);client.notify('textDocument/didOpen',{textDocument:{uri,languageId:'ternscript',version:doc.version,text:doc.getText()}});};
  const report=e=>output.appendLine(String(e));
  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument(d=>open(d).catch(report)),
    vscode.workspace.onDidChangeTextDocument(e=>{if(e.document.languageId==='ternscript'){const uri=e.document.uri.toString();if(!opened.has(uri)){open(e.document).catch(report);return;}client.notify('textDocument/didChange',{textDocument:{uri,version:e.document.version},contentChanges:[{text:e.document.getText()}]});}}),
    vscode.workspace.onDidCloseTextDocument(d=>{const uri=d.uri.toString();if(opened.delete(uri)){client.notify('textDocument/didClose',{textDocument:{uri}});diagnostics.delete(d.uri);}})
  );
  for(const d of vscode.workspace.textDocuments)open(d).catch(report);
  const select={language:'ternscript',scheme:'file'};
  const ask=async(method,d,p)=>{await open(d);return client.request(method,{textDocument:{uri:d.uri.toString()},...(p?{position:{line:p.line,character:p.character}}:{})});};
  context.subscriptions.push(
    vscode.languages.registerCompletionItemProvider(select,{provideCompletionItems:async(d,p)=>{const r=await ask('textDocument/completion',d,p);return (r?.items||[]).map(x=>{const i=new vscode.CompletionItem(x.label,(x.kind||1)-1);i.detail=x.detail;return i;});}},'.'),
    vscode.languages.registerHoverProvider(select,{provideHover:async(d,p)=>{const r=await ask('textDocument/hover',d,p);if(!r)return;const m=new vscode.MarkdownString();m.appendCodeblock(r.contents.value,'ternscript');return new vscode.Hover(m);}}),
    vscode.languages.registerDocumentSymbolProvider(select,{provideDocumentSymbols:async d=>(await ask('textDocument/documentSymbol',d)||[]).map(s=>new vscode.DocumentSymbol(s.name,'',(s.kind||1)-1,range(s.range),range(s.selectionRange)))}),
    vscode.languages.registerDocumentFormattingEditProvider(select,{provideDocumentFormattingEdits:async d=>(await ask('textDocument/formatting',d)||[]).map(e=>vscode.TextEdit.replace(range(e.range),e.newText))})
  );
}
async function deactivate(){if(client){await client.close();client=null;}}
module.exports={activate,deactivate};
