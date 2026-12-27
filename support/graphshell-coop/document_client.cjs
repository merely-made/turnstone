// Input driver for two independent Turnstone instances. All selections,
// publication, room edits, browsing and review go through the app's controls.
const fs=require("node:fs"),path=require("node:path");
const {delay}=require("./document_machine.cjs");
const {PNG}=require("playwright-core/lib/utilsBundle");
const check=(ok,why)=>{if(!ok)throw Error(why);};
const exact=s=>typeof s==="string"?new RegExp("^"+escape(s)+"(?: "+escape(s)+")?$","i"):s;
const escape=s=>s.replace(/[.*+?^${}()|[\]\\]/g,"\\$&");
async function until(label,predicate,ms=135000) {
 const end=Date.now()+ms;
 while(Date.now()<end) {
    const value=await predicate();if(value)return value;
    await delay(330);
 }
 throw Error("Timed out: "+label);
}
function short(person){return Buffer.from(person).toString("hex").slice(0,12);}
class Client {
 constructor(page,machine,port,out) {
    this.page=page;this.machine=machine;this.origin="http://127.0.0.1:"+port;
    this.port=port;this.out=out;this.errors=[];this.member=undefined;
    this.keep=false;this.ask=false;
    this.coop=page.locator('[aria-label="Document Co-op"]').first();
    page.setDefaultTimeout(35000);
    page.on("crash",()=>this.trace("Browser page crashed"));
    page.on("console",ev=>{if(ev.type()==="error")this.trace("browser error "+ev.text().split("#")[0].slice(0,120));});
    page.on("pageerror",e=>this.errors.push(e.message.slice(0,100)));
    page.on("dialog",async d=>{
       const message=d.message();
       if(d.type()==="confirm"&&message.includes("guest through reloads")){
          this.ask=true;
          if(this.keep)await d.accept();else await d.dismiss();
       }else if(d.type()==="prompt"&&message.includes("invitation")&&this.invite)await d.accept(this.invite);
       else if(d.type()==="prompt"&&message==="Annotate"&&this.annotation)await d.accept(this.annotation);
       else if(d.type()==="confirm"&&message.startsWith("Post your note as")){
          this.review=message;
          if(this.approve&&message.includes(this.approve))await d.accept();
          else await d.dismiss();
       }else await d.dismiss();
    });
 }
 trace(s){console.log(this.machine+": "+s);}
 async shot(name) {
    const file=path.join(this.out,this.machine+"-"+name+".png");
    if(fs.existsSync(file))return;
    await this.page.screenshot({path:file,timeout:20000});
 }
 async mount(reload=false) {
    const page=this.page;
    if(this.machine==="recipient"&&!this.cdp){
       this.cdp=await page.context().newCDPSession(page);
       await this.cdp.send("Browser.setPermission",{permission:{name:"persistent-storage"},setting:"granted",origin:this.origin});
    }
    const nav={waitUntil:"domcontentloaded",timeout:220000};
    if(reload)await page.reload(nav);else await page.goto(this.origin+"/turnstone.html?render_backend=webgl2",nav);
    await until("Turnstone loaded on "+this.machine,async()=>{
       if(this.errors.length)throw Error("Page error: "+this.errors[0]);
       const status=await page.locator("#startup").textContent({timeout:2000}).catch(()=>"");
       if(/could not open|WebGL.*failed/i.test(status))throw Error(status.slice(0,140));
       return await page.locator("#graphshell[data-ready=true]").count()>0;
    },260000);
    await delay(1700);this.trace(reload?"reopened":"ready");
 }
 async status(){return this.coop.ariaSnapshot();}
 async seen(re){return re.test(await this.status());}
 async expect(re){return until(String(re)+" on "+this.machine,()=>this.seen(re));}
 find(label,n=0) {return this.coop.getByRole("button",{name:exact(label)}).nth(n);}
 any(label){return this.page.getByRole("button",{name:exact(label)}).first();}
 async tap(control,toolbar=false) {
    const mouse=this.page.mouse;
    for(let attempt=0;attempt<9;attempt++){
       const b=await control.boundingBox();
       if(!b||!b.height||!b.width){
          await mouse.move(1350,660);await mouse.wheel(0,attempt%2===0?8000:-440);await delay(690);continue;
       }
       const x=b.x+b.width/2,y=b.y+b.height/2;
       if(!toolbar&&(y<90||y>=963)){
          await mouse.move(1350,660);await mouse.wheel(0,Math.max(-800,Math.min(800,y-520)));await delay(800);continue;
       }
       check(x>0&&x<1500&&y>0&&y<990,"Control outside workspace: "+JSON.stringify(b));
       await mouse.click(x,y);await delay(480);return;
    }
    throw Error("Could not scroll to "+control);
 }
 async followPoint(actor,target,text){
    // Presence adds two rows below the former end of the inspector. Keep
    // moving down until the real button is visible. Do not alternate back up
    // when a Point expires between an accessibility read and a layout frame.
    const label=new RegExp("^Follow .*"+actor+" points to "+target);
    const control=this.find(label);
    this.trace("locating Follow after collapsed notice");
    await until("visible Follow at this exact target",async()=>{
       const b=await control.boundingBox({timeout:16500}).catch(()=>null);
       this.trace("Follow y: "+(b?.y??"off-screen"));
       if(!b||!b.height||!b.width||b.y+b.height>this.page.viewportSize().height-12||b.y<80){
          if(await this.seen(/Stop following/))return true;
          await this.page.mouse.move(1350,660);
          await this.page.mouse.wheel(0,b&&b.height&&b.y<80?-260:870);
          await delay(950);return false;
       }
       this.trace("press Follow");
       await this.page.mouse.click(b.x+b.width/2,b.y+b.height/2);
       await delay(1200);
       return this.seen(/Stop following/);
    },145000);
    await this.expect(new RegExp("➜ .*"+text));
 }
 async click(label,n=0) {
    this.trace("press "+label);await this.tap(this.find(label,n));
 }
 async tools(){await this.tap(this.any("Panes"),true);await this.tap(this.any(/^Document tools/),true);await delay(1200);}
 async showCoop(){
    if(!(await this.coop.isVisible())){
       const inspect=this.any(/^(Graph tools|Inspect)(?: Inspect)?$/i);
       if(await inspect.isVisible())await this.tap(inspect,true);
    }
    await this.page.mouse.move(1350,670);
    await this.page.mouse.wheel(0,8500);await delay(980);
 }
 async open(invite,keep){
    this.invite=invite;this.keep=keep;this.ask=false;
     await this.showCoop();
    await this.click("Open invitation");
    await until("invitation mounted",async()=>await this.find("Check access").count()||await this.seen(/signed in as/),80000);
    if(!await this.seen(/signed in as/))await this.click("Check access");
    await this.expect(/signed in as/);
    const status=await this.status();
    const actor=status.match(/signed in as ([a-f0-9]+)/)[1];
    if(this.member)check(this.member===actor,"Rejoin changed guest identity");
    this.member=actor;
    if(keep)check(this.ask&&status.includes("through reloads"),"Temporary identity not retained in tab");
    else check(!this.ask,"Unexpected resident identity prompt");
    this.trace("admitted");
 }
 async access(count){
    const re=new RegExp(count+" shared selections?");
    if(!await this.seen(re))await this.click("Check access");
    await this.expect(re);
 }
 async key(name,wait=680){await this.page.keyboard.press(name);await delay(wait);}
 async type(text){await this.page.keyboard.type(text,{delay:90});await delay(400);}
 async select(text){
    await this.key("/");await this.type(text);await this.key("Enter",1000);await this.key("ArrowDown",900);
 }
 async intake(file) {
    await this.tools();
    await this.tap(this.any(/Add an object/i));
    const choose=this.any(/Choose a file/i);
    for(let n=0;n<4;n++){
       const b=await choose.boundingBox();
       if(b&&b.y<196&&b.y>=85)break;
       await this.page.mouse.move(450,190); await this.page.mouse.wheel(0,b?b.y-130:165);await delay(950);
    }
    const selected=this.page.waitForEvent("filechooser",{timeout:22000});
    await this.tap(choose);
    await (await selected).setFiles(file);
    await delay(3100); await this.tools();
    await this.tap(this.any("Read"),true);await delay(2600);
    await this.tap(this.any("Map"),true);await delay(1350);
    await this.page.mouse.click(778,529);await delay(760);
    await this.key("p",1400);
 }
 async stageSheet(){
    this.trace("picking a local spreadsheet");
    await this.intake({name:"private-observations.csv",mimeType:"text/csv",buffer:Buffer.from(
       "Season,Count\nSpringwatch,23\nAutumnwatch,48\n")});
    await this.select("Springwatch");
    await this.share("Season count");
 }
 async share(credit){
    await this.key("s");await this.type(credit);await this.key("Enter",4500);
 }
 async nextRevision(){
    // The first approved target remains a specific row of the prior reading.
    // The author must explicitly select and review a replacement.
    await this.tap(this.any(/^(Graph tools|Inspect)(?: Inspect)?$/i),true);
    await delay(800);
    await this.page.mouse.click(920,555);await delay(800);
    await this.select("Autumnwatch");
    await this.share("Season count revised");
    await this.showCoop();
    await this.expect(/Credit: Season count revised/);
 }
 async stageMixed(){
    this.trace("picking local HTML");
    await this.intake({name:"pond-private.html",mimeType:"text/html",buffer:Buffer.from(
       '<!doctype html><meta charset=utf-8><title>Working with document parts</title><h1>Notes from the pond</h1><p>The dragonflies returned at dusk.</p><p>The water lilies had closed.</p>'+
       '<img alt="unheld" src="'+this.origin+'/not-requested-image"><script>fetch("'+this.origin+'/not-requested-script")</script>')});
    await this.select("dragon");await this.key("Space",930);
    await this.select("lili");
    await this.page.mouse.click(216,935);await delay(900);await this.page.mouse.click(824,935);await delay(960);
    await this.type("0 0 1120 280 | Pond");await this.key("Enter",8000);
    await this.tap(this.any("Map"),true);await delay(2200);
    this.trace("mixed clip staged");
 }
 async inspectOriginal(){
    await this.page.mouse.click(145,935);await delay(1200);  // Select
    await this.page.mouse.click(781,935);await delay(1300);  // Inspect
    const status=this.page.getByRole("status").filter({hasText:/dom\.text · dom:\d+/}).first();
    await status.waitFor({state:"attached",timeout:40000});
    const label=await status.innerText();
    check(label.includes("dom:"),"Original text node not found");
    return label.slice(label.indexOf("dom.text"));
 }
 async returnToSource(original){
    await this.click(/^My source · part-2/);
    await this.expect(/Opening the original selection on your private Map/);
    const body=this.page.locator("body");
    await until("exact private source",async()=>/Original edition · fixed selection/.test(await body.ariaSnapshot()));
    await this.shot("original-selection");
    check(await this.inspectOriginal()===original,"Annotation returned a different private DOM target or edition");
    await this.shot("original-target");
 }
 async reviewMixed() {
    await this.expect(/Pond.*3 selected/);
    const state=await this.status();
    for(const term of ["image/png","width: 1120, height: 280","link: part-0 → part-1","link: part-0 → part-2","dragonflies","water lilies"]){
        check(state.includes(term),"Preview missing "+term);
    }
    check(!/pond-private|not-requested/.test(state),"Unexpected private origin");
    await this.click("Deposit: off");
    await this.click("Point: off");
    await this.click("Keep: off");
    await this.click("Review audience and terms");
    await this.expect(/Confirm contribution/);
 }
 async chip(){
    const img=PNG.sync.read(await this.page.screenshot({timeout:35000}));
    let x0=img.width,x1=0,y0=img.height,y1=0;
    for(let y=300;y<735;y++)for(let x=390;x<1180;x++){
       const at=(y*img.width+x)*4,[r,g,b]=img.data.subarray(at,at+3);
       if(r<.7*g&&g>60&&Math.abs(g-b)<10){
          x0=Math.min(x0,x);x1=Math.max(x1,x);y0=Math.min(y0,y);y1=Math.max(y1,y);
       }
    }
    return {x:x0,y:y0,w:x1-x0+1,h:y1-y0+1};
 }
 async openFocused(){
    const inspect=await this.coop.isVisible();
    let chip=await this.chip();
    if(chip.w<50){
       await this.page.mouse.click(inspect?618:778,529);await delay(1400);chip=await this.chip();
    }
    if(chip.w>=50&&chip.w<=120&&chip.h<46){
       await this.page.mouse.click(chip.x+chip.w-41,chip.y+chip.h-13);
    }else if(chip.w<220){await this.key("p");}
    await until("retained parts open",async()=> (await this.chip()).w>=220,60000);
 }
 async stagePrivateNote(note,part="dragon"){
    this.trace("reopening the private copy without either peer");
    await this.mount(true);
    const body=this.page.locator("body");
    await until("retained document after offline reopen",async()=>/Retained contribution/.test(await body.ariaSnapshot()));
    await this.shot("offline");
    const clip=this.page.getByRole("group",{name:/Retained contribution/}).first();
    if(await clip.count()){
       const b=await clip.boundingBox();
       if(b&&b.width>0&&b.width<400)await this.tap(clip,true);
    }
    await this.tap(this.any("Read"),true);await delay(4300);
    await until("retained reader open",async()=>{
       const state=await body.ariaSnapshot();
       check(!/Could not read retained|Missing retained|retained.*failed/i.test(state),"Retained clip unavailable");
       if(this.errors.length)throw Error("Offline reader exception: "+this.errors[0]);
       return !/Reading verified retained clip/.test(state);
    },280000);
    await this.tap(this.any("Map"),true);await delay(1500);
    await this.openFocused();await this.shot("offline-parts");
    await this.select(part);
    await this.page.mouse.click(282,935);await delay(900);
    await this.page.mouse.click(526,935);await delay(950);
    await this.type(note);await this.key("Enter",5000);
    // The canvas footer can update before its Inspect mirror. Let that
    // transaction settle before navigating. Proof of commitment comes on
    // the next reload, from a draft with the exact actor, target and text.
    for(let i=0;i<8;i++){
       const state=await body.ariaSnapshot();
       check(!/canvas refresh failed/i.test(state),"Offline note could not refresh the graph");
       if(/Associations saved · reference only/.test(state))break;
       await delay(5000);
    }
    await this.shot("offline-draft");
 }
 async reviewPrivateNote(note,part){
    this.review=undefined;this.approve=undefined;
    await this.click("Review private notes");
    await until("Review private note before posting",()=>this.review);
    check(this.review.includes(note)&&this.review.includes(this.member)&&
       this.review.split("\n")[1]?.startsWith(part),"Inexact private draft attribution, target or body");
    await this.expect(/Notes kept private/);
    this.review=undefined;this.approve=note;
    await this.click("Review private notes");
    await until("Resubmit after authority recheck",()=>this.review);
    this.approve=undefined;
 }
 async readMixed(){
    await this.click("Read approved selection");
    await this.expect(/dragonflies/);
    const state=await this.status();
    for(const term of ["image/png","width: 1120, height: 280","link → part-1","link → part-2","dragonflies","water lilies"]){
       check(state.includes(term),"Disclosed reading missing "+term);
    }
    check(!/pond-private|not-requested|Request Export/.test(state),"Private origin disclosed or Export allowed");
 }
}
module.exports={Client,check,until,short};
