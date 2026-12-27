// Invoke with the same CHROME, WEB_PKG, PEER, NODE_PATH as document_tabs.
// Add PEER_HOST (SSH alias), REMOTE_PEER and REMOTE_CHROME (absolute paths).
// Mode "local" drives the same path on two disposable local profiles.
const {Client,check,until,short}=require("./document_client.cjs");
const machine=require("./document_machine.cjs");
const {delay}=machine;
const fs=require("node:fs"),path=require("node:path");
const [out,mode,scenario="mixed"]=process.argv.slice(2);
const {PEER,PEER_HOST,REMOTE_PEER,REMOTE_CHROME}=process.env;
const host=mode==="physical"?PEER_HOST:null;
if(!["source","live","mixed","presence"].includes(scenario))throw Error("Expected mixed, live, presence or source");
if(!out||!path.isAbsolute(out)||!["local","physical","draft"].includes(mode)||!PEER||!process.env.WEB_PKG||
   (mode==="physical"&&(!host||!REMOTE_PEER||!REMOTE_CHROME)))throw Error("Expected an absolute NEW capture directory, local or physical, and peer settings");
fs.mkdirSync(out);
const clients=[];
const rights={point:true,contribute:true,annotate:true,arrange:true,retain:true,export:false};
const message=s=>console.log(String(s).replace(/[#?&](?:document-coop|signal|invite)=[^\s"]+/gi,"[redacted]").slice(0,2200));
async function retain(recipient){
 await recipient.click("Request Keep");await delay(1400);
 await recipient.click("Finish Keep");
 await until("approved private save",async()=>{
    if(recipient.errors.length)throw Error("Storage exception: "+recipient.errors[0]);
    const seen=await recipient.status();
    if(/Private save failed|Storage busy|Grant or contribution changed/.test(seen))throw Error(seen.slice(-200));
    if(/Waiting for permission/.test(seen)&&seen.includes("Finish Keep"))await recipient.click("Finish Keep");
    return /Approved selection saved privately/.test(seen);
 },275000);
 await recipient.shot("retained");
}
async function localDraft(port){
 const owner=machine.peer(null,PEER,"loopback-owner");
 const c=new Client(await machine.localBrowser(),"recipient",port,out);
 clients.push(c);
 await c.mount();
 const invite=await owner("browser",{editor:true});
 await c.open(invite,true);
 await owner("grant-browser");
 await c.access(1);
 await c.click("Read approved selection");
 await c.expect(/A reviewed passage/);
 await retain(c);
 const note="Dusk";
 await c.stagePrivateNote(note,"review");
 const before=await owner("view");
 check(before.notes===0&&before.points===0,"An offline selection or draft was sent");
 await c.mount(true);
 await c.open(invite,true);
 await c.access(1);
 await c.click("Read approved selection");
 await c.expect(/A reviewed passage/);
 check((await owner("view")).notes===0,"Automatic submission on reconnect");
 await c.reviewPrivateNote(note,"p");
 await c.expect(new RegExp(note));
 check((await owner("view")).notes===1,"Expected exactly one approved annotation");
 await c.click("Review private notes");
 await c.expect(/No unsent private notes/);
 await c.shot("resubmitted");
 check(c.errors.length===0,"Page exception");
 message("Temporary guest reload: retained draft, explicit resubmission and duplicate suppression passed");
}
async function revise({writer,recipient,owner,native,state,view}){
 await writer.expect(/Credit: Season count/);
 check(await writer.seen(/Springwatch/)&&!await writer.seen(/Autumnwatch|private-observations/),"First review disclosed another row");
 const invite=await owner("browser",{editor:true});
 await recipient.open(invite,true);
 const person=(await view()).members.find(m=>short(m)===recipient.member);
 await owner("permissions",{person,rights});
 await writer.expect(new RegExp("Include "+recipient.member));
 const live=async()=>{
   await writer.click("Include "+recipient.member);
   await writer.click("Point: off");
   await writer.click("Review audience and terms");
   await writer.expect(/Confirm contribution/);
   await writer.click("Confirm contribution");
 };
 await live();
 const first=await state("Live admission",s=>s.items===1&&s.deposits===0&&s.available===1);
 await recipient.expect(/1 shared selections/);
 await recipient.click("Read approved selection");
 await recipient.expect(/Springwatch/);
 await writer.click("Mark newer version available");
 await recipient.expect(/Newer version available/);
 await recipient.click("Read approved selection");
 await recipient.expect(/Springwatch/);
 check(!await recipient.seen(/Autumnwatch|Season count revised/),"A notice published the replacement");
 await recipient.shot("reviewed-version");
 await writer.nextRevision();
 await writer.click("Review replacement");
 await writer.expect(/Replace Live revision/);
 await writer.shot("replacement-review");
 await live();
 await state("approved replacement",s=>s.items===1&&!s.newer&&s.available===1&&
   s.disclosed[0][0].item===first.disclosed[0][0].item&&
   s.disclosed[0][0].revision!==first.disclosed[0][0].revision);
 await recipient.expect(/Season count revised/);
 await recipient.click("Read approved selection");
 await recipient.expect(/Autumnwatch/);
 check(!await recipient.seen(/Springwatch/),"The retired reply won over the new revision");
 await recipient.shot("approved-replacement");
 await writer.click(new RegExp("^Remove "+recipient.member+" .*this revision"));
 await writer.click("Confirm 1 audience changes");
 await recipient.expect(/0 shared selections/);
 check(!await recipient.seen(/Autumnwatch|Season count/),"Lost access left a stale offer");
 await writer.click(new RegExp("^Approve "+recipient.member));
 await writer.click("Confirm 1 audience changes");
 await recipient.expect(/1 shared selections/);
 await native("disconnect");
 await state("Live disabled",s=>s.items===1&&s.available===0);
 await recipient.expect(/offline/);
 check(!await recipient.seen(/Read approved selection|Springwatch|Autumnwatch/),"Live body outlived the contributor");
 await recipient.shot("live-offline");
 message(mode+" passed: Live notice, CSV review, new revision, withdrawal, reapproval and provider loss");
}
async function presence({writer,recipient,state,view},target,text){
 // Different browser layouts: leave space for the transient Reveal/Follow
 // row below the collapsed item at the end of a long Inspect panel.
 const original=writer.page.viewportSize();
 await writer.page.setViewportSize({...original,height:1120});
 await delay(2000);
 await recipient.expect(/Selected privately/);
 check((await view()).points===0,"Ordinary selection sent Point");
 // The 15-second expiry starts at the sender. Observe and follow concurrently
 // instead of waiting for replies from the native owner and the other tab.
 await writer.showCoop();
 let following=false;
 const refreshPoint=async()=>{
    // Slow software renderers can take longer than one presence lifetime
    // to lay out a reading. Each refresh still needs another actual Point.
    for(let i=0;i<18&&!following;i++){
       await recipient.click("Point");
       for(let n=0;n<24&&!following;n++)await delay(250);
    }
 };
 const [refresh,point,follow]=await Promise.allSettled([
    refreshPoint(),
    state("scope point",s=>s.points===1).then(s=>{
       const [actor,key,selected]=s.pointTargets[0];
       const [approved]=s.disclosed[0];
       check(short(actor)===recipient.member&&selected===target&&
          key.item===approved.item&&key.revision===approved.revision,
          "Point did not identify the original reviewed revision");
    }),
    (async()=>{
       const sign=await until("collapsed Point indicator",async()=>{
          const text=await writer.status();
          return /Someone is pointing here/.test(text)&&text;
       });
       check(sign.includes(recipient.member+" points to "+target),"Wrong Point actor or target");
       await writer.followPoint(recipient.member,target,text);
       following=true;
    })().finally(()=>{following=true;})
 ]);
 const presenceError=[refresh,point,follow].find(result=>result.status==="rejected");
 if(presenceError){
    message("Presence check failed: "+presenceError.reason.message);
    await writer.shot("follow-failure");
 }else await writer.shot("following");
 await writer.page.setViewportSize(original);await delay(2000);
 if(await writer.seen(/Stop following/)){
    await writer.click("Stop following");
    await until("follow stopped",async()=>!await writer.seen(/Stop following/));
 }else check(presenceError,"Missing deliberate Stop following control");
 await recipient.click("Stop pointing");
 await state("point withdrawn",s=>s.points===0);
 return presenceError;
}
async function pointOnly({writer,recipient,owner,native,state,view}){
 // A faster diagnostic with the fixture's own two linked parts. Both Point
 // and Follow remain ordinary UI gestures on the real participating hosts.
 await native("publish");
 await state("fixture deposit",s=>s.deposits===1);
 await recipient.open(await owner("browser",{editor:false}),true);
 const person=(await view()).members.find(m=>short(m)===recipient.member);
 await owner("permissions",{person,rights:{...rights,arrange:false,annotate:false,contribute:false}});
 await native("approve",{person});
 await recipient.expect(/1 shared selections/);
 await recipient.click("Read approved selection");
 await recipient.expect(/A reviewed passage/);
 await recipient.click(/A reviewed passage/);
 const error=await presence({writer,recipient,state,view},"p","A reviewed passage");
 if(error)throw error.reason;
 message(mode+" passed: explicit Reader Point on linked passage, collapsed marker, Follow and Stop");
}
async function run(){
 const {port,unexpected}=await machine.serve();
 if(mode==="draft")return localDraft(port);
 const writer=new Client(await machine.localBrowser(),"contributor",port,out);
 clients.push(writer);
 const recipient=new Client(host?await machine.remoteBrowser(host,REMOTE_CHROME,port):await machine.localBrowser(),"recipient",port,out);
 clients.push(recipient);
 await Promise.all(clients.map(c=>c.mount()));
 if(scenario==="live")await writer.stageSheet();else if(scenario!=="presence")await writer.stageMixed();
 const owner=machine.peer(host,host?REMOTE_PEER:PEER,"network-owner");
 const native=machine.peer(null,PEER,"guest");
 const view=()=>owner("view");
 const state=(name,predicate)=>until(name,async()=>{const x=await view();return predicate(x)&&x;});
 const contact=await native("contact");
 const handoff=await owner("invite",{contact,editor:true});
 const guest=await native("join",{handoff});
 await writer.open(await native("lend",{card:handoff.card}),false);
 check(writer.member===short(guest.actor),"The resident did not lend its own identity");
 if(scenario==="presence")return pointOnly({writer,recipient,owner,native,state,view});
 if(scenario==="live")return revise({writer,recipient,owner,native,state,view});
 const original=scenario==="source"?await writer.inspectOriginal():null;
 await writer.reviewMixed();
 await writer.shot("mixed-preview");
 check((await view()).items===0,"The preview already published content");
 await writer.click("Confirm contribution");
 await state("mixed deposit",s=>s.items===1&&s.deposits===1&&s.available===1);
 const invite=await owner("browser",{editor:true});
 await recipient.open(invite,true);
 const identity=(await view()).members.find(m=>short(m)===recipient.member);
 check(identity&&recipient.member!==writer.member,"Expected independent participants");
 await owner("permissions",{person:identity,rights});
 await recipient.expect(/0 shared selections/);
 check(!await recipient.seen(/dragonflies|Pond|Read approved selection/),"Admission bypassed approval");
 await writer.expect(new RegExp("Approve "+recipient.member));
 await writer.click(new RegExp("^Approve "+recipient.member));
 await writer.click("Confirm 1 audience changes");
 await recipient.expect(/1 shared selections/);
 await recipient.readMixed();
 await recipient.shot("approved");
 await recipient.click(/dragonflies/);
 const presenceError=await presence({writer,recipient,state,view},"part-1","dragonflies");
 await recipient.click("Clear private selection");
 await recipient.click(/water lilies/);
 await recipient.expect(/Selected privately/);
 recipient.annotation="Return to the lilies";
 await recipient.click("Annotate");
 await writer.expect(/Return to the lilies/);
 const noted=await view();
 check(noted.notes===1&&short(noted.annotations[0])===recipient.member,"Incorrect annotation attribution");
 // Traverse the returned association, not our own selection. The endpoint
 // has the reviewed reading's part id and resolves to the second passage.
 await writer.click(/^Reveal part-2/);
 await writer.expect(/➜ .*water lilies/);
 await writer.shot("returned");
 if(original){
    await writer.returnToSource(original);
    check(!await recipient.seen(/My source|dom\.text|dom:\d+|pond-private/),"Private source appeared in the guest view");
    check((await view()).notes===1&&(await view()).points===0,"Private return changed the room");
    message("Annotation returned to its original private DOM target and edition");
 }
 await retain(recipient);
 await native("disconnect");
 await writer.page.close();
 writer.trace("original reader closed");
 check((await view()).available===1,"Deposit lost when contributor left");
 await recipient.click("Collapse selection");
 await recipient.readMixed();
 await recipient.shot("without-contributor");
 const offline="Before dusk";
 await recipient.stagePrivateNote(offline);
 check((await view()).notes===1&&(await view()).points===0,"Offline interaction was sent");
 await recipient.mount(true);
 await recipient.open(invite,true);
 await recipient.access(1);
 await recipient.readMixed();
 check((await view()).notes===1,"Reconnecting posted a private note");
 await recipient.reviewPrivateNote(offline,"part-1");
 await state("attributed response from retained selection",s=>s.notes===2&&s.annotations.every(p=>short(p)===recipient.member));
 await recipient.expect(new RegExp(offline));
 await recipient.click("Review private notes");
 await recipient.expect(/No unsent private notes/);
 await recipient.shot("resubmitted");
 check(unexpected.length===0&&!clients.some(c=>c.errors.length),"Unexpected loads or page exceptions");
 if(presenceError)throw presenceError.reason;
 message(mode+" passed: real mixed capture, admission, approval, quiet selection, Point, Follow, response and retained deposit");
}
run().catch(async e=>{
 process.exitCode=1;
 message("FAILED: "+e.message);
 for(const c of clients){
   try{await c.shot("failure");message(c.machine+": "+(await c.page.locator("body").ariaSnapshot()).slice(-1200));}catch{}
 }
}).finally(machine.close);
