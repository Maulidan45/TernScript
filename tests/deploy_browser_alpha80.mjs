import {createRequire} from 'node:module';
const {chromium}=createRequire(import.meta.url)('playwright');
const browser=await chromium.launch({...(process.env.TERN_CHROME?{executablePath:process.env.TERN_CHROME}:{}),headless:true});
try {
 const page=await browser.newPage();
 await page.goto('http://127.0.0.1:'+process.argv[2]);
 await page.getByRole('button',{name:'Tambah'}).click();
 if(await page.locator('#value').innerText()!=='1')throw Error('Wasm counter failed');
 await page.locator('#token').fill(process.argv[3]);
 await page.locator('#number').fill('21');
 await page.getByRole('button',{name:'Coba API'}).click();
 await page.waitForFunction(()=>document.querySelector('#result').textContent==='42');
 if(await page.locator('#token').inputValue()!=='')throw Error('Token persisted');
 console.log('PASS real Chromium Wasm and authenticated native API');
}finally{await browser.close()}
