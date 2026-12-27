// Launch disposable, synthetic Co-op peers on one or two machines. Browser
// signaling is machine-local: only the test controller and static bundle
// use SSH forwarding. The two native parties exchange their own Iroh tickets.
const fs = require("node:fs"), http = require("node:http"), path = require("node:path");
const {spawn} = require("node:child_process"), {once} = require("node:events");
const {createInterface} = require("node:readline");
const {chromium} = require("playwright-core");
const waiting = new Set();
const stop = [];
const delay = ms => new Promise(resolve=>setTimeout(resolve,ms));
async function bounded(p, label, timeout=45000) {
 let t;
 try {return await Promise.race([p,new Promise((_,reject)=>{
    t=setTimeout(()=>reject(Error(label+" timed out")),timeout);
 })]);} finally {clearTimeout(t);}
}
function processPipe(cmd,args) {
 const child=spawn(cmd,args,{stdio:["pipe","pipe","pipe"],windowsHide:true});
 child.stdin.on("error",()=>{});
 child.stderr.resume(); // stderr can include browser endpoints and bearer data
 child.on("error",()=>{});
 const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
 const closed=once(child,"close").catch(()=>[1]);
 waiting.add(closed);closed.then(()=>waiting.delete(closed));
 return {child, closed, read:async label=>{
   const next=await bounded(lines.next(),label);
   if(next.done)throw Error(label+" stopped");
   return next.value;
 }};
}
const ssh=(args=[])=>["-T","-o","BatchMode=yes","-o","ConnectTimeout=8",
 "-o","StrictHostKeyChecking=yes","-o","ForwardAgent=no","-o","ForwardX11=no",
 "-o","ExitOnForwardFailure=yes",...args];
function peer(host,exe,role) {
 if(!exe||!path.isAbsolute(process.env.PEER||""))throw Error("Use an absolute example binary path");
 if(host&&!/^\/[a-zA-Z0-9_./-]+$/.test(exe))throw Error("Expected an absolute Linux peer path");
 const lifetime=Number(process.env.COOP_FIXTURE_SECONDS||300);
 if(!Number.isInteger(lifetime)||lifetime<1||lifetime>1800)throw Error("Expected a fixture lifetime of 1 to 1800 seconds");
 const command=host?processPipe("ssh",[...ssh(),host,"env","COOP_FIXTURE_SECONDS="+lifetime,exe,role]):processPipe(exe,[role]);
 stop.push(()=>command.child.stdin.end('{"do":"quit"}\n'));
 let pending=false;
 return async (verb,args={})=>{
   if(pending)throw Error("Overlapping fixture commands");
   pending=true;
   try {
     command.child.stdin.write(JSON.stringify({do:verb,...args})+"\n");
     const line=await command.read(role+"/"+verb);
     const answer=JSON.parse(line);
     if(!Object.hasOwn(answer,"ok"))throw Error(role+"/"+verb+" refused: "+answer.error);
     return answer.ok;
   } finally {pending=false;}
 };
}
async function serve() {
 const root=path.resolve(__dirname,"../../ports/graphshell/web");
 const pkg=path.resolve(process.env.WEB_PKG);
 const unexpected=[];
 const server=http.createServer((req,res)=>{
   let page;
   try {page=decodeURIComponent(new URL(req.url,"http://localhost").pathname);}
   catch {res.writeHead(400).end();return;}
   if(page.startsWith("/not-requested"))unexpected.push(page);
   if(page==="/favicon.ico"){res.writeHead(204).end();return;}
   const js=page.startsWith("/pkg/"),base=js?pkg:root;
   const file=path.resolve(base,"."+(js?page.slice(4):page));
   const mime={".js":"text/javascript",".mjs":"text/javascript",".wasm":"application/wasm",
    ".css":"text/css",".html":"text/html",".json":"application/json",".ttf":"font/ttf",
    ".ico":"image/x-icon",".png":"image/png",".woff2":"font/woff2",".svg":"image/svg+xml"}[path.extname(file)];
   if(!file.startsWith(base+path.sep)||!mime||!fs.existsSync(file)||!fs.statSync(file).isFile()){
      res.writeHead(404).end();return;
   }
   const compress=(req.headers["user-agent"]||"").includes("Linux")&&file.endsWith(".wasm")&&(req.headers["accept-encoding"]||"").includes("gzip");
   res.writeHead(200,{"content-type":mime,"cache-control":"private, max-age=3600",
      ...(compress?{"content-encoding":"gzip"}:{"content-length":fs.statSync(file).size})});
   const source=fs.createReadStream(file).on("error",()=>res.destroy());
   if(compress)source.pipe(require("node:zlib").createGzip({level:2})).pipe(res);
   else source.pipe(res);
 });
 server.listen(0,"127.0.0.1");await once(server,"listening");
 stop.push(()=>{server.close();server.closeAllConnections();});
 return {unexpected,port:server.address().port};
}
const options=["--no-first-run","--disable-background-networking","--window-size=1500,990"];
const screen={width:1500,height:990};
async function localBrowser() {
 const context=await chromium.launchPersistentContext("",{
    executablePath:process.env.CHROME,headless:true,args:options,viewport:screen,deviceScaleFactor:1});
 stop.push(()=>context.close());
 return context.pages()[0]||context.newPage();
}
// On SSH EOF only this child and the disposable profile we issued are retired.
// No browser profile, CDP listener or package is reused on the peer.
const helper=String.raw`
import pathlib, subprocess, sys, tempfile, time, os
root=pathlib.Path.home()/"Code/testing/turnstone"
binary=pathlib.Path(sys.argv[1]).expanduser()
with tempfile.TemporaryDirectory(dir=root,prefix="coop-tab-") as profile:
    chrome=subprocess.Popen([binary,"--user-data-dir="+profile,"--headless=new",
      "--remote-debugging-address=127.0.0.1","--remote-debugging-port=0",
      "--no-first-run","--disable-background-networking","--disable-dev-shm-usage",
      "--window-size=1500,990","about:blank"],stdin=subprocess.DEVNULL,
      stderr=subprocess.DEVNULL,stdout=subprocess.DEVNULL,start_new_session=True)
    try:
        port=pathlib.Path(profile,"DevToolsActivePort")
        for _ in range(250):
            if port.exists() or chrome.poll() is not None:break
            time.sleep(0.1)
        if not port.exists():raise RuntimeError("Chromium did not publish its local automation port")
        print(int(port.read_text().splitlines()[0]),flush=True)
        sys.stdin.readline()
    finally:
        if chrome.poll() is None:chrome.terminate()
        try:chrome.wait(timeout=10)
        except subprocess.TimeoutExpired:
            chrome.kill()
            chrome.wait(timeout=5)
        for _ in range(30):
            try:os.killpg(chrome.pid,0)
            except ProcessLookupError:break
            time.sleep(.2)
`;
async function port() {
 const socket=require("node:net").createServer();
 socket.listen(0,"127.0.0.1");await once(socket,"listening");
 const number=socket.address().port;socket.close();await once(socket,"close");
 return number;
}
async function remoteBrowser(host,remoteChrome,assetPort) {
 if(!/^[a-zA-Z0-9_.-]+$/.test(host)||host.startsWith("-"))throw Error("Use an SSH alias");
 if(!/^\/[a-zA-Z0-9_./-]+$/.test(remoteChrome))throw Error("Expected an absolute Linux Chromium path");
 const runner=processPipe("ssh",[...ssh(),host,"python3 -u -c '"+helper+"' "+remoteChrome]);
 stop.push(()=>runner.child.stdin.end("\n"));
 const cdp=Number(await runner.read("Remote Chromium"));
 if(!Number.isInteger(cdp)||cdp<1024||cdp>65535)throw Error("Invalid automation port");
 const local=await port();
 const tunnel=processPipe("ssh",[...ssh(["-L","127.0.0.1:"+local+":127.0.0.1:"+cdp,
    "-R","127.0.0.1:"+assetPort+":127.0.0.1:"+assetPort]),host,"echo ready; cat >/dev/null"]);
 stop.push(()=>tunnel.child.stdin.end());
 if(await tunnel.read("SSH loopback forwards")!=="ready")throw Error("Missing test forwards");
 const browser=await chromium.connectOverCDP("http://127.0.0.1:"+local);
 stop.push(()=>browser.close());
 const context=browser.contexts()[0];
 const page=context.pages()[0]||await context.newPage();
 await page.setViewportSize(screen);
 return page;
}
async function close() {
 for(const f of stop.reverse())try {await bounded(Promise.resolve(f()),"shutdown",10000);}catch {}
 await bounded(Promise.all([...waiting]),"child shutdown",35000);
}
module.exports={peer,serve,localBrowser,remoteBrowser,close,delay};
