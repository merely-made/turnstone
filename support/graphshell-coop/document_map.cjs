const fs=require("node:fs"), http=require("node:http"), path=require("node:path"), {once}=require("node:events");
const {chromium}=require("playwright-core");
const {PNG}=require("playwright-core/lib/utilsBundle");
const root=path.resolve(__dirname,"../../ports/graphshell/web");
const pkg=process.env.WEB_PKG;
const out=process.argv[2];
const mode=process.argv[3]||"map";
if(require.main===module)fs.mkdirSync(out);
const msg=(s)=>console.log(String(s).replace(/[#?&](document-coop|invite|signal)=\S+/gi,"[redacted]").slice(0,2000));
const assert=(b,s)=>{if(!b)throw Error(s)};
const delay=(ms)=>new Promise(resolve=>setTimeout(resolve,ms));
let unexpectedLoads=0;
const server=http.createServer((req,res)=>{
 const page=decodeURIComponent(new URL(req.url,"http://localhost").pathname);
 if(page.startsWith("/not-requested"))unexpectedLoads++;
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
let page,browser;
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
function expandedButton(pathToShot){
 const img=PNG.sync.read(fs.readFileSync(pathToShot)), brightness=[];
 for(let y=240;y<730;y++)for(let x=530;x<1200;x++){
   const p=4*(img.width*y+x),r=img.data[p],g=img.data[p+1],b=img.data[p+2];
   if(r<.7*g && g>60 && Math.abs(g-b)<10)brightness.push([x,y]);
 }
 if(!brightness.length)return;
 return {x:Math.min(...brightness.map(a=>a[0])),y:Math.min(...brightness.map(a=>a[1])),w:Math.max(...brightness.map(a=>a[0]))-Math.min(...brightness.map(a=>a[0]))+1,h:Math.max(...brightness.map(a=>a[1]))-Math.min(...brightness.map(a=>a[1]))+1};
}
// A successful focus request does not prove the reader drew its highlight.
// The fixture has black text on white. Detect the selection tint in either
// line without relying on an exact font, color space or subpixel position.
async function hasSelection(y){
 const png=PNG.sync.read(await page.screenshot({clip:{x:70,y:y-10,width:238,height:22}}));
 let pixels=0;
 for(let i=0;i<png.data.length;i+=4){
   const [r,g,b]=png.data.subarray(i,i+3);
   if(r>105 && b-r>15 && b>g && g>=r)pixels++;
 }
 return pixels>180;
}
async function mapTest(port=server.address().port){
 const pageButton=(pattern)=>page.getByRole("button",{name:pattern}).first();
 if(mode==="detail"){
   const open=async()=>{
     await tap(pageButton(/^Panes( Panes)?$/),true);
     await tap(pageButton(/^Graph controls/),true);
     await eventually(async()=>await pageButton(/^Map detail: default/).count()>0,"Map detail controls");
   };
   const defaultSetting=/Simplify distant icons on crowded Maps by default/;
   const pressed=async(pattern,on)=>eventually(async()=>
     await pageButton(pattern).getAttribute("aria-pressed")===String(on),String(pattern)+" pressed="+on);
   await open();
   await pressed(defaultSetting,false);
   await tap(pageButton(/^Map detail: full/),true);
   await pressed(/^Map detail: full/,true);
   await tap(pageButton(defaultSetting),true);
   await pressed(defaultSetting,true);
   await pressed(/^Map detail: full/,true);
   await shot("local-override");
   await page.reload({waitUntil:"domcontentloaded",timeout:160000});
   await eventually(async()=>await page.locator("#graphshell").getAttribute("data-ready")==="true","reopen saved Map detail",160000);
   await open();
   await pressed(defaultSetting,true);
   await pressed(/^Map detail: default/,true);
   await tap(pageButton(/^Map detail: adaptive/),true);
   await pressed(/^Map detail: adaptive/,true);
   await tap(pageButton(/^Map detail: default/),true);
   await pressed(/^Map detail: default/,true);
   await shot("default-restored");
   return;
 }
 await tap(pageButton(/^Panes( Panes)?$/),true);
 await tap(pageButton(/^Document tools/),true);
 await delay(1300);
 await shot("tools");
 const add=pageButton(/Add an object/i);
 msg("Intake controls "+(await page.locator("body").ariaSnapshot()).split("\n").filter(s=>/New (node|object)|Add|Import|Open|Read/.test(s)).slice(-22).join("\n"));
 await tap(add);
 await shot("intake");
 const choose=pageButton(/Choose a file/i);
 for(let n=0;n<3;n++){
   const b=await choose.boundingBox();
   msg("Choose bounds "+JSON.stringify(b));
   if(b && b.y<196 && b.y>=85)break;
   await page.mouse.move(450,190);await page.mouse.wheel(0,b?b.y-130:165); await delay(1100);
 }
 await shot("file");
 const file=page.waitForEvent("filechooser",{timeout:20000});
 await tap(choose);
 if(mode==="read-cell"){
   await (await file).setFiles({name:"pond.csv",mimeType:"text/csv",buffer:Buffer.from(
     "unselected,dragonflies,not part of the selection\nmore,other,fields")});
 }else await (await file).setFiles({name:"passage.html",mimeType:"text/html",buffer:Buffer.from(
    '<!doctype html><meta charset=utf-8><title>Working with document parts</title><h1>Notes from the pond</h1><p>The dragonflies returned at dusk.</p><p>The water lilies had closed.</p>'+
    '<img alt="unheld" src="http://127.0.0.1:'+port+'/not-requested-image"><script>fetch("http://127.0.0.1:'+port+'/not-requested-script")</script>')});
 await delay(2400);
 await shot("source");
 msg("Saved: "+(await page.locator("body").ariaSnapshot()).split("\n").filter(s=>/passage|Read|Open|Saved|Selected|details|Pond|Add an object/i.test(s)).slice(-22).join("\n"));
 await tap(pageButton(/^Panes( Panes)?$/),true);await tap(pageButton(/^Document tools/),true);
 await delay(600);
 await tap(pageButton(/^Read(?: Read)?$/),true);
 await delay(2200);
 await shot("reading");
 await tap(pageButton(/^Map(?: Map)?$/),true);
 await delay(1200);
 await shot("bound");
 let chip=expandedButton(path.join(out,"bound.png"));
 if(!chip){
   await page.mouse.click(778,529);
   await delay(900);
   await shot("refocused");
   chip=expandedButton(path.join(out,"refocused.png"));
 }
 msg("Parts button: "+JSON.stringify(chip));
 assert(chip && chip.w>=78 && chip.w<=106 && chip.h>=24 && chip.h<40,"Missing Parts button on focused Map page");
 // Focus the surface (not the tools pane) before invoking the Map shortcut.
 await page.mouse.click(778,529);
 await delay(600);
 await page.keyboard.press("p");
 await delay(1000);
 await shot("parts");
 const header=expandedButton(path.join(out,"parts.png"));
 msg("Panel: "+JSON.stringify(header));
 assert(header && header.w>225,"Parts panel failed to expand");
 await page.keyboard.press("m");await delay(1400);await shot("mixed");
 await page.keyboard.press("m");await delay(1400);
 await page.keyboard.press("/");await page.keyboard.type("dragonflies",{delay:85});await page.keyboard.press("Enter");await delay(1000);await shot("find");
 await page.keyboard.press("ArrowDown"); await delay(900); await shot("selected");
 if(mode==="read-cell"){
   // The Read command in the View group, then the painted return
   // button on the selection page. Inspector actions may be offscreen.
   await page.mouse.click(748,935);
   await delay(1400);
   await shot("read-cell");
   await tap(pageButton(/^Inspect(?: Inspect)?$/),true);
   const state=()=>page.locator("body").ariaSnapshot();
   await eventually(async()=>/Read selection · table.cell · csv\/0\/1/.test(await state()),"held CSV cell in Read selection");
   await eventually(async()=>/button "Back to Map/.test(await state()),"selection return action");
   const read=(await state()).split("Read selection · table.cell")[1].split("Back to Map")[0];
   assert(read.includes("dragonflies") && !read.includes("unselected") && !read.includes("not part of the selection"),"Cell reader included other cells or lost the selected cell");
   await shot("read-cell-tools");
   await page.mouse.click(121,966);
   await eventually(async()=>/Back on Map · csv\/0\/1/.test(await state()),"exact cell on Map");
   await shot("read-cell-return");
   assert(unexpectedLoads===0,"Fallback requested missing content");
   msg("Read selection and return preserved only csv/0/1");
   return;
 }
 if(mode==="reveal"){
   const hit=async(x,y=935)=>{await page.mouse.click(x,y);await delay(1250)};
   await hit(748); // Read the first paragraph.
   await eventually(async()=>/tab "Read" \[selected\]/.test(await page.locator("body").ariaSnapshot()),"revealed reader");
   await eventually(()=>hasSelection(187),"first paragraph painted in Read");
   await shot("to-read");
   // Deliberately select a different paragraph in the actual reader.
   await page.mouse.move(74,218);
   await page.mouse.down();
   await page.mouse.move(245,218,{steps:12});
   await page.mouse.up();
   await eventually(()=>hasSelection(218),"second paragraph painted in Read");
   await shot("read-selection");
   await tap(pageButton(/^Map(?: Map)?$/),true);
   await delay(1300);
   await hit(145); // Select
   await hit(640); // From Read
   await shot("from-read");
   await hit(781); // Inspect
   await shot("exact-range");
   await tap(pageButton(/^Inspect(?: Inspect)?$/),true);
   await eventually(async()=>/dom\.text · dom:14 · utf8 0\.\.26/.test(await page.locator("body").ariaSnapshot()),"second text node and its native range");
   assert(!unexpectedLoads,"Reveal triggered a document request");
   msg("Read returned a range from the second paragraph");
   return;
 }
 if(mode==="references"){
   const tools=async()=>{
     await tap(pageButton(/^Inspect(?: Inspect)?$/),true);
     await delay(850);
   };
   const status=()=>page.locator("body").ariaSnapshot();
   const footer=async x=>{await page.mouse.click(x,935);await delay(650)};
   await footer(285);  // Links
   await footer(483);  // Tag
   await page.keyboard.type("wetland",{delay:95});
   await page.keyboard.press("Enter");
   await delay(2600);
   await shot("tag");
   await footer(646);  // Refs
   await delay(800);
   await shot("reference");
   await tools();
   await eventually(async()=>/Reference only · tag wetland/.test(await status()),"tag at the original reading");
   await page.reload({waitUntil:"domcontentloaded",timeout:160000});
   await eventually(async()=>await page.locator("#graphshell").getAttribute("data-ready")==="true","reopened personal graph",160000);
   await delay(2700);
   const next=pageButton(/^Next private reference/);
   if(!await next.count())await tools();
   await eventually(async()=>await next.count()>0,"journal replay");
   for(let n=0;n<8;n++){
     const rect=await next.boundingBox();
     if(rect && rect.y>90 && rect.y<930 && rect.height)break;
     await page.mouse.move(1350,680);
     await page.mouse.wheel(0,rect?rect.y-430:620);
     await delay(1250);
   }
   await tap(next);
   await eventually(async()=>/Reference only · tag wetland · dom:\d+ · Fixed/.test(await status()),"fixed reference after reload");
   const record=(await status()).split("\n").find(line=>line.includes("Reference only"));
   assert(!record.includes("dragonflies"),"Reference kept private source text");
   assert(!unexpectedLoads,"Reference triggered a document request");
   msg(record);
   await shot("replayed");
   return;
 }
 if(mode==="share"){
   await page.keyboard.press("s");await delay(700);
   await page.keyboard.type("Pond study",{delay:85});await page.keyboard.press("Enter");
   await delay(3200);await shot("private-clip");await page.keyboard.press("Escape");
   return;
 }
 if(mode==="insert"){
   await page.mouse.click(211,935);await delay(800);await shot("keep-actions");await page.mouse.click(1034,935);await delay(4500);await shot("note");
   await tap(pageButton(/^Panes( Panes)?$/),true);await tap(pageButton(/^Document tools/),true);
   await eventually(async()=>/Pond notes/.test(await page.locator("body").ariaSnapshot()),"private note",35000);
   await shot("note-attached");msg("Private note attached");
   return;
 }
 await page.keyboard.press("c"); await delay(2600); await shot("clip");
 assert(unexpectedLoads===0,"Opening a picked document fetched missing content or ran its script");
 msg("No fetch of absent image or script endpoint");
 msg("Clip status: "+(await page.locator("body").ariaSnapshot()).split("\n").filter(s=>/clip|saved|Read |selected|Open|passage|denied|error/i.test(s)).slice(-20).join("\n"));
 await tap(pageButton(/^Panes( Panes)?$/),true);await tap(pageButton(/^Document tools/),true);
 await delay(2000);
 await shot("clip-storage");
 msg("Clip storage: "+(await page.locator("body").ariaSnapshot()).split("\n").filter(s=>/Graph status|save|failed|Object|passage|selection/i.test(s)).slice(-14).join("\n"));
 await eventually(async()=>{
   const state=await page.locator("body").ariaSnapshot();
   const fail=state.split("\n").find(s=>/Intake save failed|Object saved · canvas refresh failed/.test(s));
   if(fail)throw Error(fail);
   return /Document selection/.test(state);
 },"retained clipped member",90000);
 await shot("attached");
 msg("Retained document selection attached in Map");
}
async function eventually(predicate, label, timeout=45000) {
 const start=Date.now();
 while(Date.now()-start<timeout){
   if(await predicate())return;
   await delay(400);
 }
 throw Error("Timed out waiting for "+label);
}
async function run(){
 server.listen(0,"127.0.0.1"); await once(server,"listening");
 browser=await chromium.launch({headless:process.env.HEADLESS==="1",executablePath:process.env.CHROME||"C:/Program Files/Google/Chrome/Application/chrome.exe",
    args:["--no-first-run","--disable-background-networking","--window-size=1540,1080"]});
 page=await browser.newPage({viewport:{width:1500,height:990},deviceScaleFactor:1});
 const faults=[];
 page.on("pageerror",e=>{faults.push(e.message);msg("Page error "+e.message)});
 page.on("console",line=>{if(line.type()==="error")msg("Browser error "+line.text())});
 page.on("dialog", async d=>{
   if(mode==="insert" && d.message().startsWith("Insert a fixed quotation"))await d.accept("0");
   else if(mode==="insert" && d.message()==="Private note title")await d.accept("Pond notes");
   else if(mode==="insert" && d.message().startsWith("Insert into"))await d.accept("Wetland observations");
   else await d.dismiss();
 });
 const origin="http://127.0.0.1:"+server.address().port;

 await page.goto(origin+"/turnstone.html?render_backend=webgl2",{waitUntil:"domcontentloaded",timeout:160000});
 await eventually(async()=> {
    const status=(await page.locator("#startup").textContent())||"";
    if(status.includes("could not open"))throw Error(status);
    return (await page.locator("#graphshell").getAttribute("data-ready"))==="true"
 }, "Turnstone mounted",160000);
 await delay(1000); await shot("map");
 await mapTest();
 assert(!faults.length,"Runtime errors: "+faults.join(", "));
}
exports.stage=async (tab,port)=>{ page=tab;await mapTest(port); };
if(require.main===module)run().catch(async e=>{
 msg("FAILED: "+e.message);process.exitCode=1;
 if(page){
   try{await shot("failure")}catch{}
   try{msg((await page.locator("body").ariaSnapshot()).slice(-1800))}catch{}
 }
}).finally(async()=>{
 if(browser)await browser.close();
 server.close();server.closeAllConnections();
});
