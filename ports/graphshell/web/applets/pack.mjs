// Opens a mere.signed-pack/1 file. CBOR is read under RFC 8949 section 4.2.1 and the signature is
// a detached COSE_Sign1 (RFC 9052) by one Ed25519 did:key.
const text = new TextDecoder('utf-8', { fatal: true });
const utf8 = new TextEncoder();
const same = (a, b) => a.length === b.length && a.every((byte, i) => byte === b[i]);
const compare = (a, b) => {
  for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] - b[i];
  return a.length - b.length;
};

class Reader {
  constructor(bytes) { this.bytes = bytes; this.at = 0; }
  take(length) {
    if (length > this.bytes.length - this.at) throw new Error('Pack ends early');
    return this.bytes.subarray(this.at, this.at += length);
  }
  head() {
    const [first] = this.take(1);
    const info = first & 31;
    if (info < 24) return [first >> 5, info];
    if (info > 27) throw new Error('Pack is not canonical');
    const width = 1 << (info - 24);
    let value = 0n;
    for (const byte of this.take(width)) value = value << 8n | BigInt(byte);
    if (value < (width === 1 ? 24n : 1n << BigInt(width * 4))) throw new Error('Pack is not canonical');
    if (value > BigInt(Number.MAX_SAFE_INTEGER)) throw new Error('Pack holds a number out of range');
    return [first >> 5, Number(value)];
  }
  item(depth = 0) {
    if (depth > 32) throw new Error('Pack is nested too deeply');
    const [major, value] = this.head();
    if (major === 0) return value;
    if (major === 1) return -1 - value;
    if (major === 2) return this.take(value).slice();
    if (major === 3) return text.decode(this.take(value));
    if (major === 4) {
      const items = [];
      for (let i = 0; i < value; i++) items.push(this.item(depth + 1));
      return items;
    }
    if (major === 5) {
      const map = new Map();
      let last;
      for (let i = 0; i < value; i++) {
        const start = this.at;
        const key = this.item(depth + 1);
        const encoded = this.bytes.subarray(start, this.at);
        if (typeof key === 'object' || last && compare(last, encoded) >= 0) throw new Error('Pack is not canonical');
        last = encoded;
        map.set(key, this.item(depth + 1));
      }
      return map;
    }
    if (major === 7 && (value === 20 || value === 21)) return value === 21;
    throw new Error('Pack holds an unexpected value');
  }
}

export function decode(bytes) {
  const reader = new Reader(bytes);
  const value = reader.item();
  if (reader.at !== bytes.length) throw new Error('Bytes follow the pack');
  return value;
}

function head(major, value) {
  if (value < 24) return [major << 5 | value];
  if (value < 0x100) return [major << 5 | 24, value];
  if (value < 0x10000) return [major << 5 | 25, value >> 8, value & 255];
  return [major << 5 | 26, value >>> 24, value >> 16 & 255, value >> 8 & 255, value & 255];
}
function join(...parts) {
  const out = new Uint8Array(parts.reduce((total, part) => total + part.length, 0));
  let at = 0;
  for (const part of parts) { out.set(part, at); at += part.length; }
  return out;
}
const bstr = bytes => join(head(2, bytes.length), bytes);

export function toBeSigned(protectedHeader, payload) {
  return join([0x84, 0x6a], utf8.encode('Signature1'), bstr(protectedHeader), bstr([]), bstr(payload));
}

function fromBase58(value) {
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
  const out = [];
  for (const char of value) {
    let carry = alphabet.indexOf(char);
    if (carry < 0) throw new Error('Malformed signer');
    for (let i = 0; i < out.length; i++) { carry += out[i] * 58; out[i] = carry & 255; carry >>= 8; }
    while (carry) { out.push(carry & 255); carry >>= 8; }
  }
  for (const char of value) { if (char !== '1') break; out.push(0); }
  return Uint8Array.from(out.reverse());
}

function signer(kid) {
  const value = text.decode(kid);
  if (value.length > 80 || !value.startsWith('did:key:z')) throw new Error('Malformed signer');
  const key = fromBase58(value.slice('did:key:z'.length));
  if (key.length !== 34 || key[0] !== 0xed || key[1] !== 0x01) throw new Error('Signer is not an Ed25519 key');
  return key.slice(2);
}

function fromBase64url(value) {
  if (!/^[A-Za-z0-9_-]+$/.test(value)) throw new Error('Malformed signature');
  return Uint8Array.from(atob(value.replaceAll('-', '+').replaceAll('_', '/')), char => char.charCodeAt(0));
}

async function verify(binding, payload) {
  if (typeof binding !== 'string' || !binding.startsWith('cose-sign1:')) throw new Error('Unknown signature');
  const bytes = fromBase64url(binding.slice('cose-sign1:'.length));
  if (bytes[0] !== 0xd2) throw new Error('Malformed signature');
  // COSE_Sign1 holds a null payload, which a pack never does.
  const reader = new Reader(bytes.subarray(1));
  if (reader.take(1)[0] !== 0x84) throw new Error('Malformed signature');
  const protectedHeader = reader.item();
  const unprotected = reader.item();
  if (reader.take(1)[0] !== 0xf6) throw new Error('Signature carries its own payload');
  const signature = reader.item();
  if (reader.at !== reader.bytes.length || !(protectedHeader instanceof Uint8Array) ||
    !(unprotected instanceof Map) || unprotected.size || !(signature instanceof Uint8Array) || signature.length !== 64) {
    throw new Error('Malformed signature');
  }
  const header = decode(protectedHeader);
  if (!(header instanceof Map) || header.size !== 3 || header.get(1) !== -19 || header.get(3) !== 'mere.pack/2' ||
    !(header.get(4) instanceof Uint8Array)) {
    throw new Error('Signature is not for a pack');
  }
  const raw = signer(header.get(4));
  const key = await crypto.subtle.importKey('raw', raw, 'Ed25519', false, ['verify']);
  if (!await crypto.subtle.verify('Ed25519', key, signature, toBeSigned(protectedHeader, payload))) throw new Error('Broken pack signature');
  return raw;
}

const hex = bytes => Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');

export async function openPack(bytes, contributor) {
  const carrier = decode(bytes);
  const canonical = carrier instanceof Map && carrier.get('pack');
  const signatures = carrier instanceof Map && carrier.get('signatures');
  if (!canonical || carrier.size !== 3 || carrier.get('format') !== 'mere.signed-pack/1' ||
    !(canonical instanceof Uint8Array) || !Array.isArray(signatures) || signatures.length !== 1) {
    throw new Error('Not a signed pack');
  }
  const author = hex(await verify(signatures[0], canonical));
  if (contributor !== undefined && author !== contributor) throw new Error('Contributor is not the pack author');
  const pack = decode(canonical);
  if (!(pack instanceof Map) || pack.get('format') !== 'mere.pack/2') throw new Error('Not a pack');
  const body = pack.get('body')?.get('participant');
  return {
    id: pack.get('id'),
    name: body instanceof Map && body.get('label') || pack.get('id'),
    version: pack.get('version'),
    author,
    scopes: pack.get('scopes'),
    parts: pack.get('parts').map(part => ({ name: part.get('name'), role: part.get('role'), digest: part.get('digest'), bytes: part.get('bytes') })),
  };
}

export function partHolds(part, bytes, blake3) {
  return part.bytes === bytes.length && part.digest.length === 34 && part.digest[0] === 0x1e && part.digest[1] === 32 &&
    same(part.digest.subarray(2), blake3(bytes));
}
