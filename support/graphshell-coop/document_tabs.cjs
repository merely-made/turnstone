// Qualification for the real Turnstone web bundle, Chrome, and the synthetic
// native owner. Every run uses a disposable profile and a new local origin.
// Grant only the browser's storage permission; never replace the storage API.
const fs=require("node:fs"), http=require("node:http"), path=require("node:path"), {once}=require("node:events");
const {spawn}=require("node:child_process"), {createInterface}=require("node:readline");
const {chromium}=require("playwright-core");
const root=path.resolve(__dirname,"../../ports/graphshell/web");
const pkg=process.env.WEB_PKG;
const peer=process.env.PEER;
const out=process.argv[2],mode=process.argv[3];
if(!peer||!pkg||!out||!path.isAbsolute(out)||!["reload","resident","memory","share"].includes(mode)){
  throw Error("Set PEER and WEB_PKG, then run with an absolute new evidence directory and reload, resident, memory or share");
}
fs.mkdirSync(out);
const msg=(s)=>console.log(String(s).replace(/[#?&](document-coop|invite|signal)=\S+/gi,"[redacted]").slice(0,2000));
const assert=(b,s)=>{if(!b)throw Error(s)};
const delay=(ms)=>new Promise(resolve=>setTimeout(resolve,ms));

let unheld=0;
const server=http.createServer((req,res)=>{
 const page=decodeURIComponent(new URL(req.url,"http://localhost").pathname);

 if(page.startsWith("/not-requested"))unheld++;
 if(page==="/favicon.ico"){res.writeHead(204).end();return;}
 const js=page.startsWith("/pkg/"), base=path.resolve(js?pkg:root);
 const file=path.resolve(base,"."+(js?page.slice(4):page));
 const mime={".js":"text/javascript",".mjs":"text/javascript",".wasm":"application/wasm",".css":"text/css",".html":"text/html",".json":"application/json",".ttf":"font/ttf",".ico":"image/x-icon",".png":"image/png",".woff2":"font/woff2",".svg":"image/svg+xml"}[path.extname(file)];
 if(!file.startsWith(base+path.sep)||!mime||!fs.existsSync(file)||!fs.statSync(file).isFile()){
   res.writeHead(404).end(); return;
 }
 res.writeHead(200,{"content-type":mime,"content-length":fs.statSync(file).size,"cache-control":"no-store"});
 fs.createReadStream(file).pipe(res);
});
let browser, owner, page, coop, request, invite;
let storageChoice=false;
async function startOwner(){
 owner=spawn(peer,["loopback-owner"],{stdio:["pipe","pipe","ignore"],windowsHide:true});
 const reader=createInterface({input:owner.stdout})[Symbol.asyncIterator]();
 request=async(cmd)=>{
   owner.stdin.write(JSON.stringify(cmd)+"\n");
   let timer;
   const line=await Promise.race([reader.next(),new Promise(resolve=>{timer=setTimeout(()=>resolve({done:true}),20000)})])
     .finally(()=>clearTimeout(timer));
   assert(!line.done,"Owner command "+cmd.do+" timed out");
   return JSON.parse(line.value);
 };
 const response=await request({do:mode==="resident"?"resident":"browser",editor:mode!=="memory"});
 assert(typeof response.ok==="string"&&response.ok.startsWith("#document-coop="),"No invitation returned");
 invite=response.ok;
}
const shot=async file=>page.screenshot({path:path.join(out,file+".png"),timeout:20000});
async function tap(locator,toolbar=false){
 for(let i=0;i<4;i++){
   const b=await locator.boundingBox({timeout:12000});
   if(!b||!b.height||!b.width){
     await page.mouse.move(1350,670); await page.mouse.wheel(0,i%2===0?8500:-480);
     await delay(1000); continue;
   }
   const x=b.x+b.width/2,y=b.y+b.height/2;
   if(!toolbar && (y<85||y>=965)){
     await page.mouse.move(1350,670); await page.mouse.wheel(0,y<85?y-430:8500);
     await delay(1300);continue;
   }
   if(x<0||x>=1500)throw Error("Button outside workspace "+JSON.stringify(b));
   await page.mouse.click(x,y);await delay(480);
   return;
 }
 throw Error("Could not scroll to button");
}
async function button(label){
 const target=coop.getByRole("button",{name:new RegExp('^'+label+'(?: '+label+')?$','i')}).first();
 msg(label+" "+JSON.stringify(await target.boundingBox({timeout:20000})));
 return tap(target);
}
async function eventually(predicate, label, timeout=45000) {
 const start=Date.now();
 while(Date.now()-start<timeout){
   if(await predicate())return;
   await delay(400);
 }
 throw Error("Timed out waiting for "+label);
}
async function open(){
 await eventually(async()=> (await page.locator("#graphshell").getAttribute("data-ready"))==="true","mount",180000);
 await delay(1400);
 coop=page.locator("body");
 if(!(await page.locator('[aria-label="Document Co-op"]').first().isVisible())){
    const tools=page.getByRole("button",{name:/^(Graph tools|Inspect)(?: Inspect)?$/i}).first();
    if(await tools.isVisible())await tap(tools);
 }
 await page.mouse.move(1350,670);
 await page.mouse.wheel(0,8500);
 await delay(1200);
 await button("Open invitation");
}
async function inspect(actor){
 const read=coop.getByRole("button",{name:"Read approved selection"}).first();
 const check=coop.getByRole("button",{name:"Check access"}).first();
 await eventually(async()=>await read.count()||await check.count(),"browser admission",75000);
 let requested=false;
 await eventually(async()=>{
    if(await read.count())return true;
    if(await check.count() && (!requested || /No invitation mounted|Wait for the current request/.test(await coop.ariaSnapshot()))){
       await tap(check);requested=true;
    }
    return false;
 },"scoped grant",75000);
 const status=await coop.ariaSnapshot();
 assert(status.includes("signed in as "+actor),"The browser used the wrong identity");
 if(mode!=="resident"){
    assert(storageChoice,"Browser did not ask the guest");
    const kept=mode==="reload";
    const persisted=await page.evaluate(()=>navigator.storage.persisted());
    assert(persisted===kept,"Expected actual persistence="+kept);
    assert(status.includes(kept?"through reloads":"memory only"),"Wrong availability label");
 }else assert(!storageChoice,"A resident was prompted for a temporary identity");
 await button("Read approved selection");
 const passage=coop.getByRole("button",{name:/A reviewed passage/}).first();
 await eventually(async()=>await passage.count(),"disclosed body");
 await page.mouse.move(1350,670);await page.mouse.wheel(0,8500);await delay(1000);
 await tap(passage);
 await delay(800);
 if(!await coop.getByRole("button",{name:/^Point$/}).count())await tap(passage);
 assert((await request({do:"view"})).ok.points===0,"Ordinary selection broadcast presence");
 assert(!await coop.getByRole("button",{name:"Request Export"}).count(),"Export overrode contributor terms");
 await button("Point");
 await eventually(async()=> (await request({do:"view"})).ok.points===1,"Point");
}
async function run(){
 server.listen(0,"127.0.0.1");await once(server,"listening");
 const origin="http://127.0.0.1:"+server.address().port;
 const options={headless:process.env.HEADED!=="1",executablePath:process.env.CHROME,
   viewport:{width:1500,height:990},deviceScaleFactor:1,
   args:["--no-first-run","--disable-background-networking","--window-size=1540,1080"]};
 browser=await chromium.launchPersistentContext("",options);
 page=browser.pages()[0]||await browser.newPage();
 const faults=[];
 page.on("pageerror",e=>{faults.push(e.message);msg("Page error "+e.message)});
 const cdp=await browser.newCDPSession(page);
 if(mode!=="resident")await cdp.send("Browser.setPermission",{
    permission:{name:"persistent-storage"},setting:mode==="reload"?"granted":"denied",origin
 });
 page.on("dialog",async d=>{
    if(d.type()==="confirm"&&d.message().includes("guest through reloads")){
       storageChoice=true;await d.accept();
    }else if(d.type()==="prompt"&&d.message().includes("invitation"))await d.accept(invite);
    else if(d.type()==="prompt"&&d.message()==="Annotate")await d.accept("Cross-format evidence");
    else await d.dismiss();
 });
 await page.goto(origin+"/turnstone.html?render_backend=webgl2",{waitUntil:"domcontentloaded",timeout:180000});
 await eventually(async()=> (await page.locator("#graphshell").getAttribute("data-ready"))==="true","initial mount",180000);
 if(mode==="share")await require("./document_map.cjs").stage(page,server.address().port);
 await startOwner();
 await open();
 let actor;
 await eventually(async()=>{
   const granted=(await request({do:"grant-browser"})).ok;
   if(!granted)return false;
   assert(granted.members.length===1,"Unexpected multiple admission");
   actor=Buffer.from(granted.members[0]).toString("hex").slice(0,12);
   return true;
 },"authenticated admission",75000);
 if(mode==="share"){
   await eventually(async()=>{
     const snapshot=await coop.ariaSnapshot();
     const check=coop.getByRole("button",{name:/^Check access/}).first();
     if(!snapshot.includes("signed in as "+actor) && await check.count())await tap(check);
     return snapshot.includes("signed in as "+actor)&&snapshot.includes("Pond study");
   },"admission and retained selection preview",70000);
   await button("Deposit: off");
   await button("Review audience and terms");
   await eventually(async()=>/Confirm contribution/.test(await coop.ariaSnapshot()),"confirmation");
   const summary=await page.locator('[aria-label="Document Co-op"]').first().ariaSnapshot();
   assert(summary.includes("dragonflies") && summary.includes("Pond study"),"Missing selected material or credit");
   assert(!summary.includes("not-requested")&&!summary.includes("passage.html"),"Disclosed a private reference");
   assert((await request({do:"view"})).ok.items===1,"Published before confirmation");
   await shot("review");
   await button("Confirm contribution");
   await eventually(async()=> (await request({do:"view"})).ok.deposits===2,"browser deposit",60000);
   await shot("contribution");
   await button("Forget guest");
   await eventually(async()=>await coop.getByRole("button",{name:"Open invitation"}).count(),"forget");
   const state=(await request({do:"restart"})).ok;
   assert(state.available===2&&state.deposits===2,"Document did not survive provider and owner restart");
   assert(unheld===0&&faults.length===0,"Unexpected source loads or script errors");
   msg("share passed: picked HTML to private clip, preview, guest deposit, Forget and owner restart");
   return;
 }
 await inspect(actor);
 await shot("pointed");
 if(mode==="reload"){
    await page.reload({waitUntil:"domcontentloaded",timeout:180000});
    await open();
    await eventually(async()=> (await request({do:"view"})).ok.points===0,"stale presence cleared");
    await inspect(actor);
    assert((await request({do:"view"})).ok.members.length===1,"Reload created another participant");
    await shot("rejoined");
 }else if(mode==="memory"){
   assert(!await coop.getByRole("button",{name:"Annotate"}).count(),"Reader can annotate");
 }
 if(mode!=="memory"){
    await button("Annotate");
    await eventually(async()=> (await request({do:"view"})).ok.notes===1,"attributed annotation");
    await shot("annotation");
 }
 if(mode==="resident"){
    await request({do:"end-browser"});
 }else{
    await button("Forget guest");
    await eventually(async()=>await coop.getByRole("button",{name:"Open invitation"}).count(),"forget");
    assert(await page.evaluate(()=>sessionStorage.getItem("turnstone.guest.tab.v1")===null),"Forget retained a credential");
 }
 await eventually(async()=> (await request({do:"view"})).ok.points===0,"stale presence");
 await eventually(async()=> !await coop.getByRole("button",{name:/A reviewed passage/}).count(),"retired offers");
 await shot("closed");
 const state=(await request({do:"restart"})).ok;
 assert(state.points===0&&state.available===1&&state.deposits===1,"Unstable deposit after owner restart");
 assert(faults.length===0,"browser exceptions");
 msg(mode+" passed: independent authority + shared reading, presence, role, end and owner restart");
}
run().catch(async e=>{
 msg("FAILED: "+e.message);process.exitCode=1;
 if(page){
   try{await shot("failure")}catch{}
   try{msg((await page.locator("body").ariaSnapshot()).slice(-1500))}catch{}
 }
}).finally(async()=>{
 if(browser)await browser.close();
 if(owner&&owner.exitCode===null&&!owner.stdin.writableEnded)owner.stdin.end('{"do":"quit"}\n');
 server.close();server.closeAllConnections();
});
