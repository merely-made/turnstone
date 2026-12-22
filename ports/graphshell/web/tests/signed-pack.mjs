// node ports/graphshell/web/tests/signed-pack.mjs
import assert from 'node:assert/strict';
import { decode, openPack, partHolds } from '../applets/pack.mjs';

const unhex = value => Uint8Array.from(Buffer.from(value, 'hex'));

// RFC 8949 appendix A, the types a pack or its signature uses.
for (const [encoded, expected] of [
  ['00', 0], ['17', 23], ['1818', 24], ['1903e8', 1000], ['1a000f4240', 1000000],
  ['1b000000e8d4a51000', 1000000000000], ['20', -1], ['3903e7', -1000], ['f4', false], ['f5', true],
  ['40', unhex('')], ['4401020304', unhex('01020304')], ['60', ''], ['6449455446', 'IETF'], ['62c3bc', 'ü'],
  ['8301820203820405', [1, [2, 3], [4, 5]]], ['a0', new Map()], ['a201020304', new Map([[1, 2], [3, 4]])],
  ['a26161016162820203', new Map([['a', 1], ['b', [2, 3]]])],
]) assert.deepEqual(decode(unhex(encoded)), expected, encoded);

for (const [encoded, why] of [
  ['1817', 'a long integer'], ['190017', 'a longer integer'], ['1a0000ffff', 'a 32-bit integer that fits 16'],
  ['1b00000000ffffffff', 'a 64-bit integer that fits 32'], ['5f42010243030405ff', 'an indefinite string'],
  ['9fff', 'an indefinite array'], ['a203040102', 'unsorted keys'], ['a201020103', 'a repeated key'],
  ['0000', 'a second item'], ['4401', 'a short string'], ['f6', 'null'], ['f93c00', 'a float'], ['c001', 'a tag'],
  ['61ff', 'text that is not UTF-8'], ['1bffffffffffffffff', 'an integer JavaScript cannot hold'],
  ['81'.repeat(40) + '00', 'deep nesting'],
]) assert.throws(() => decode(unhex(encoded)), undefined, why);

// Sealed by Eidetic's `signed-pack-1.hex` test.
const sealed = unhex('a3647061636b59013fac626964782268747470733a2f2f6578616d706c652e746573742f7061636b732f6669787475726564626f6479a16b7061727469636970616e74a1656c6162656c6746697874757265646b696e64816b7061727469636970616e7465706172747381a5646e616d656c666978747572652e7761736d64726f6c656e7761736d2d636f6d706f6e656e7465627974657309656d65646961706170706c69636174696f6e2f7761736d6664696765737458221e20509c294dcd988ac7559ae9d86fde70b7c5a0b46372f9b22eee9ad1e464d827bf666372656469748066666f726d61746b6d6572652e7061636b2f326673636f706573816e706f7765723a6e61766967617465676c6963656e6365634d49546776657273696f6e65312e302e306870726f766964657380687265717569726573806b636f6e74726962757465738066666f726d6174726d6572652e7369676e65642d7061636b2f316a7369676e6174757265738178cf636f73652d7369676e313a306f525953364d424d674e72625756795a53357759574e724c7a49455744686b61575136613256354f6e6f325457743252484648564455305931686c63316c48646b46436345597856574677566b3533616b4e78556d4e685a6d6b3055486732564768324e56517a57714432574541684f7a7565624f68506459394b4776364a795a34393446486c59436562774776614c693563767266546f5f4a415865314a383867784e75355063426749367354657a4850356a484c7a697556652d7749366e75634d');
const pack = await openPack(sealed);
assert.equal(pack.id, 'https://example.test/packs/fixture');
assert.equal(pack.name, 'Fixture');
assert.equal(pack.version, '1.0.0');
assert.deepEqual(pack.scopes, ['power:navigate']);
assert.equal(pack.parts[0].role, 'wasm-component');
assert.equal((await openPack(sealed, pack.author)).author, pack.author);
await assert.rejects(openPack(sealed, '00'.repeat(32)), /Contributor/);

const digest = pack.parts[0].digest.slice(2);
assert.ok(partHolds(pack.parts[0], new TextEncoder().encode('component'), () => digest));
assert.ok(!partHolds(pack.parts[0], new TextEncoder().encode('components'), () => digest));
assert.ok(!partHolds(pack.parts[0], new TextEncoder().encode('componenT'), () => digest.map(b => b ^ 1)));

for (let i = 0; i < sealed.length; i++) {
  const changed = sealed.slice();
  changed[i] ^= 1;
  await assert.rejects(openPack(changed), undefined, `byte ${i} changed`);
}
console.log('signed-pack: ok');
