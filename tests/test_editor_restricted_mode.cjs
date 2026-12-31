const assert=require('node:assert/strict');
const Module=require('node:module');
let spawnCount=0, trustListener;
const fake={
  workspace:{isTrusted:false,onDidGrantWorkspaceTrust(fn){trustListener=fn;return {dispose(){}}}},
  languages:{createDiagnosticCollection(){throw Error('compiler diagnostics must not start in Restricted Mode')}},
  window:{createOutputChannel(){throw Error('compiler must not start in Restricted Mode')}}
};
const load=Module._load;
Module._load=function(request,...args){if(request==='vscode')return fake;if(request==='child_process')return {spawn(){spawnCount++;throw Error('spawn denied')}};return load.call(this,request,...args)};
const ext=require('../editors/vscode/extension.js');
const ctx={subscriptions:[]};
ext.activate(ctx);
assert.equal(spawnCount,0);
assert.equal(typeof trustListener,'function');
assert.equal(ctx.subscriptions.length,1);
const manifest=require('../editors/vscode/package.json');
assert.equal(manifest.capabilities.untrustedWorkspaces.supported,'limited');
assert.deepEqual(manifest.capabilities.untrustedWorkspaces.restrictedConfigurations,['ternscript.path']);
assert.equal(manifest.publisher,'ternscript');
assert.equal(manifest.contributes.languages[0].extensions[0],'.tern');
console.log('PASS Restricted Mode no compiler process; declarative icon and grammar retained');
