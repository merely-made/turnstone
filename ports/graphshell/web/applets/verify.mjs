import { blake3 } from './noble/blake3.js';
import { openPack, partHolds } from './pack.mjs';

export { openPack };
export const hex = bytes => Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
export const digest = bytes => hex(blake3(bytes));
export function verifyPart(part, bytes) {
  if (!partHolds(part, bytes, blake3)) throw new Error('Part hash or size mismatch');
}
export async function fetchBytes(url) {
  const response = await fetch(url, { cache: 'no-store' });
  if (!response.ok) throw new Error(`Fetch refused: ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}
