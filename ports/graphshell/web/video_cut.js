// A bounded, unfragmented AVC sample table. No media element, playlist,
// URL loader, script, movie references, ancillary tracks or user metadata
// enter the decoder. Time is relative to the first presented track sample.
const MiB = 1024 * 1024;
function check(ok, reason = "Unsafe or unsupported video sample table") {
  if (!ok) throw new Error(reason);
}

function avc(bytes, id) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  const uint = p => view.getUint32(p);
  function boxes(start, end) {
    const list = [];
    while (start < end) {
      check(start + 8 <= end && list.length < 8192);
      const size = uint(start);
      check(size >= 8 && size <= end - start);
      list.push({at: start + 8, end: start + size,
        type: String.fromCharCode(...bytes.subarray(start+4, start+8))});
      start += size;
    }
    return list;
  }
  function one(items, type, required = true) {
    const matches = items.filter(b => b.type === type);
    check(matches.length === 1 || (!required && !matches.length));
    return matches[0];
  }
  const inside = (box, skip=0) => boxes(box.at + skip, box.end);
  const root = boxes(0, bytes.length);
  one(root, "ftyp");
  const mdat = one(root, "mdat");
  check(!one(root,"moof",false), "Fragmented MP4 cut unavailable");
  const tracks = inside(one(root,"moov")).filter(x => x.type === "trak");
  const track = tracks.filter(t => {
    const head = one(inside(t),"tkhd");
    const version = bytes[head.at];
    check(version <= 1 && head.end - head.at >= 24);
    return uint(head.at + (version ? 20 : 12)) === id;
  });
  check(track.length === 1, "Selected track unavailable");
  const media = inside(one(inside(track[0]),"mdia"));
  const clock = one(media, "mdhd");
  check(bytes[clock.at] <= 1 && clock.end - clock.at >= 24);
  const rate = uint(clock.at + (bytes[clock.at] ? 20 : 12));
  check(rate > 0);
  const table = inside(one(inside(one(media, "minf")), "stbl"));
  const entries = inside(one(table, "stsd"), 8);
  check(entries.length === 1 && entries[0].type === "avc1", "This browser cut requires AVC in MP4");
  const entry = entries[0];
  check(entry.at + 78 <= entry.end);
  const w = view.getUint16(entry.at + 24), h = view.getUint16(entry.at + 26);
  const config = one(inside(entry,78), "avcC");
  const description = bytes.slice(config.at, config.end);
  check(description.length >= 7 && description.length <= 65536 && description[0] === 1);
  const codec = "avc1." + [...description.slice(1,4)].map(x => x.toString(16).padStart(2,"0")).join("");
  const sizes = one(table, "stsz");
  const count = uint(sizes.at + 8), fixed = uint(sizes.at + 4);
  check(count > 0 && count <= 250000 && sizes.at + 12 + (fixed?0:count*4) === sizes.end);
  function rows(name, columns, required=true) {
    const box = one(table, name, required);
    if (!box) return null;
    const n = uint(box.at+4);
    check(n <= count && n > 0 && box.at + 8 + n*columns*4 === box.end);
    return Array.from({length:n}, (_, i) => box.at+8+i*columns*4);
  }
  const keyRows = rows("stss",1,false);
  const sync = keyRows && new Set(keyRows.map(uint));
  const offsets = rows("stco",1);
  const chunks = rows("stsc",3);
  const frames = [];
  let rule = 0;
  check(uint(chunks[0]) === 1);
  for (let i=0;i<offsets.length;i++) {
    if (rule+1 < chunks.length && uint(chunks[rule+1]) === i+1) rule++;
    const n = uint(chunks[rule]+4);
    check(n>0 && frames.length+n<=count && uint(chunks[rule]+8)===1);
    let pos = uint(offsets[i]);
    for (let j=0;j<n;j++) {
      const size = fixed || uint(sizes.at+12+frames.length*4);
      check(pos>=mdat.at && size>0 && pos+size<=mdat.end);
      frames.push({data:bytes.subarray(pos,pos+size), key:!sync || sync.has(frames.length+1)});
      pos += size;
    }
  }
  check(frames.length===count && frames[0].key);
  let index=0, dts=0;
  for (const p of rows("stts", 2)) {
    const n=uint(p), duration=uint(p+4);
    check(n>0 && n<=count-index && duration>0);
    for (let i=0;i<n;i++) {
      Object.assign(frames[index++], {pts:dts, duration});
      dts += duration;
    }
  }
  check(index===count);
  const comp = one(table,"ctts",false);
  if (comp) {
    check(bytes[comp.at] <= 1);
    index=0;
    for (const p of rows("ctts",2)) {
      const n=uint(p), shift=bytes[comp.at] ? view.getInt32(p+4):uint(p+4);
      check(n>0 && n<=count-index);
      for(let i=0;i<n;i++) frames[index++].pts += shift;
    }
    check(index===count);
  }
  const origin=frames.reduce((v,f)=>Math.min(v,f.pts),Infinity);
  for (const f of frames) f.pts-=origin;
  return {frames, rate, w, h, decoder:{codec,description,codedWidth:w,codedHeight:h}};
}

const u = (n,len=Math.max(1,Math.ceil(Math.log2(n+1)/8))) => {
  const b=new Uint8Array(len);
  for(let i=len-1;i>=0;i--) { b[i]=n%256; n=Math.floor(n/256); }
  return b;
};
const join = arrays => {
  const b=new Uint8Array(arrays.reduce((a,v)=>a+v.length,0));
  let at=0;
  for(const data of arrays){ b.set(data,at); at+=data.length; }
  return b;
};
const el=(id,...parts)=>{
  const len=parts.reduce((a,v)=>a+v.length,0);
  const n=Math.max(1,Math.ceil(Math.log2(len+2)/7));
  return join([u(id),u(len+2**(n*7),n),...parts]);
};
const str=value=>new TextEncoder().encode(value);

// WebM, one independent track, no inherited headers or arbitrary tags.
// One cluster per all-intra frame; the block duration is explicit even at
// the end of a fractional selection.
function webm(w,h,frames) {
  const header=el(0x1a45dfa3,el(0x4286,u(1)),el(0x42f7,u(1)),el(0x42f2,u(4)),el(0x42f3,u(8)),
     el(0x4282,str("webm")),el(0x4287,u(4)),el(0x4285,u(2)));
  const duration=new Uint8Array(8);
  new DataView(duration.buffer).setFloat64(0,frames.at(-1).time+frames.at(-1).duration);
  const info=el(0x1549a966,el(0x2ad7b1,u(1000)),el(0x4489,duration),
    el(0x4d80,str("Turnstone")),el(0x5741,str("Turnstone")));
  const track=el(0x1654ae6b,el(0xae,el(0xd7,u(1)),el(0x73c5,u(1)),el(0x83,u(1)),
    el(0x86,str("V_VP8")),el(0xe0,el(0xb0,u(w)),el(0xba,u(h)))));
  const clusters=frames.map(f=>el(0x1f43b675,el(0xe7,u(f.time)),
    el(0xa0,el(0xa1,new Uint8Array([129,0,0,0]),f.data),el(0x9b,u(f.duration)))));
  return join([header,el(0x18538067,info,track,...clusters)]);
}

// A private subclip may refer to the self-contained WebM produced above.
// Accept only that layout, including its single independent VP8 track.
function retained(bytes) {
  const uint=b => {
    check(b.length>0 && b.length<=6);
    return b.reduce((n,x)=>n*256+x,0);
  };
  function children(bytes) {
    let i=0, out=[];
    const vint=size=>{
      const width=Math.clz32(bytes[i])-23;
      check(width>0 && width<=(size?6:4) && i+width<=bytes.length);
      const value=uint(bytes.subarray(i,i+width));
      i+=width;
      return size ? value-2**(width*7) : value;
    };
    while(i<bytes.length){
      check(out.length<13000);
      const id=vint(false),n=vint(true);
      check(n>0 && n<=bytes.length-i);
      out.push({id,data:bytes.subarray(i,i+n)});
      i+=n;
    }
    return out;
  }
  const one=(list,id)=>{
    const boxes=list.filter(box=>box.id===id);
    check(boxes.length===1);
    return boxes[0].data;
  };
  const segment=children(one(children(bytes),0x18538067));
  const props=children(one(segment,0x1549a966));
  check(uint(one(props,0x2ad7b1))===1000);
  const track=children(one(children(one(segment,0x1654ae6b)),0xae));
  check(uint(one(track,0xd7))===1 && new TextDecoder().decode(one(track,0x86))==="V_VP8");
  const video=children(one(track,0xe0));
  const w=uint(one(video,0xb0)),h=uint(one(video,0xba));
  const frames=segment.filter(b=>b.id===0x1f43b675).map(b=>{
    const items=children(b.data);
    const pts=uint(one(items,0xe7)), group=children(one(items,0xa0));
    const block=one(group,0xa1), duration=uint(one(group,0x9b));
    check(duration>0 && block.length>4 && uint(block.subarray(0,4))===0x81000000);
    return {pts,duration,data:block.subarray(4),key:true};
  });
  return {frames,w,h,rate:1000000,decoder:{codec:"vp8",codedWidth:w,codedHeight:h}};
}

export async function cutVideo(bytes,id,from,end,rate,limit,subclip=false) {
  check(globalThis.VideoEncoder && globalThis.VideoDecoder, "Video cuts unavailable · WebCodecs not present");
  check(bytes.length<=256*MiB && [id,from,end,rate,limit].every(Number.isSafeInteger)
    && rate>0 && from>=0 && end>from);
  const {frames,w,h,decoder,rate:clock}=subclip?retained(bytes):avc(bytes,id);
  if(subclip){
    check(Number.isSafeInteger(end*clock));
    from=Math.ceil(from*clock/rate); end=Math.ceil(end*clock/rate); rate=clock;
  }
  check(clock===rate && w>0 && h>0 && w*h<=33554432 && w*h*frames.length<=2**35,
    "Video timebase, size or work exceeds browser limits");
  const wanted=frames.filter(f=>f.pts>=from && f.pts<end).sort((a,b)=>a.pts-b.pts);
  check(wanted.length && wanted.length<=12000, "No complete presentation or too many frames");
  const us=t=>Math.round(t*1000000/rate);
  const start=wanted[0].pts;
  const spans=new Map(wanted.map((f,i)=>[us(f.pts), {
    time:us(f.pts-start),duration:us(Math.min(end,wanted[i+1]?.pts??f.pts+f.duration)-f.pts)
  }]));
  check(spans.size===wanted.length && wanted.every(f=>Number.isSafeInteger(f.pts*1000000)));
  const encoder={codec:"vp8",width:w,height:h,latencyMode:"realtime",bitrate:Math.min(12000000,Math.max(256000,w*h*8))};
  check((await VideoDecoder.isConfigSupported(decoder)).supported &&
    (await VideoEncoder.isConfigSupported(encoder)).supported,"This browser cannot decode this track and encode VP8");
  let failure, size=0;
  const out=[], durations=new Map();
  const error=e=>{failure=e;};
  const enc=new VideoEncoder({error,output:chunk=>{
    if(failure)return;
    try {
      const time=chunk.timestamp, duration=durations.get(time);
      check(chunk.type==="key" && duration>0);
      size+=chunk.byteLength;
      check(size<=limit,"Encoded video exceeds clip budget");
      const data=new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      out.push({time,duration,data});
    } catch(e){error(e);}
  }});
  const dec=new VideoDecoder({error,output:frame=>{
    try {
      if(failure)return;
      const span=spans.get(frame.timestamp);
      if(!span)return;
      spans.delete(frame.timestamp);
      check(frame.displayWidth===w && frame.displayHeight===h && enc.encodeQueueSize<64);
      const clean=new VideoFrame(frame,{timestamp:span.time,duration:span.duration});
      durations.set(span.time,span.duration);
      try { enc.encode(clean,{keyFrame:true}); } finally { clean.close(); }
    } catch(e){error(e);} finally {frame.close();}
  }});
  try {
    enc.configure(encoder); dec.configure(decoder);
    const expires=performance.now()+120000;
    for(const f of frames) {
      while(!failure && (dec.decodeQueueSize>=16 || enc.encodeQueueSize>=16)){
        check(performance.now()<expires,"Video decoder stalled");
        await new Promise(resolve=>setTimeout(resolve,2));
      }
      if(failure)throw failure;
      dec.decode(new EncodedVideoChunk({type:f.key?"key":"delta",timestamp:us(f.pts),duration:us(f.duration),data:f.data}));
    }
    await dec.flush(); await enc.flush();
    if(failure)throw failure;
    check(!spans.size && out.length===wanted.length,"Browser dropped selected frames");
    const result=webm(w,h,out.sort((a,b)=>a.time-b.time));
    check(result.length<=limit,"Encoded video exceeds clip budget");
    return result;
  } finally {
    if(dec.state!=="closed")dec.close();
    if(enc.state!=="closed")enc.close();
  }
}
