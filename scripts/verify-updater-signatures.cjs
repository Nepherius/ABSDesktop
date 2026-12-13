#!/usr/bin/env node
// Verifies that every updater `.sig` produced by `tauri build` is a valid minisign signature
// from the public key in src-tauri/tauri.conf.json (plugins.updater.pubkey).
//
// If the CI signing secret and the embedded public key ever drift apart, installed apps would
// silently reject every future update. Running this before a release is published turns that
// into a failed build instead.
//
// Usage: node scripts/verify-updater-signatures.cjs [bundle-dir ...]
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const confPath = path.join(root, 'src-tauri', 'tauri.conf.json');
const dirs = process.argv.slice(2);
if (dirs.length === 0) {
  dirs.push(path.join(root, 'src-tauri', 'target', 'release', 'bundle'));
}

// Tauri stores minisign keys/signatures as base64 of the whole minisign text file.
function minisignLines(b64) {
  return Buffer.from(b64.trim(), 'base64').toString('utf8').split('\n');
}

function keyIdHex(bytes) {
  return Buffer.from(bytes).reverse().toString('hex').toUpperCase();
}

const pubkeyB64 = JSON.parse(fs.readFileSync(confPath, 'utf8')).plugins?.updater?.pubkey;
if (!pubkeyB64) {
  console.error('No plugins.updater.pubkey in tauri.conf.json');
  process.exit(1);
}
const pubRaw = Buffer.from(minisignLines(pubkeyB64)[1], 'base64'); // "Ed" | keyid(8) | key(32)
const pubKeyId = pubRaw.subarray(2, 10);
const publicKey = crypto.createPublicKey({
  key: { kty: 'OKP', crv: 'Ed25519', x: pubRaw.subarray(10, 42).toString('base64url') },
  format: 'jwk',
});

function findSigs(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return findSigs(full);
    return entry.isFile() && entry.name.endsWith('.sig') ? [full] : [];
  });
}

const sigFiles = dirs.flatMap(findSigs);
if (sigFiles.length === 0) {
  console.error(`No .sig files found under: ${dirs.join(', ')}`);
  process.exit(1);
}

let failed = false;
for (const sigFile of sigFiles) {
  const artifact = sigFile.slice(0, -'.sig'.length);
  const name = path.relative(root, artifact);
  const sigRaw = Buffer.from(minisignLines(fs.readFileSync(sigFile, 'utf8'))[1], 'base64');
  const algorithm = sigRaw.subarray(0, 2).toString('latin1'); // "ED" = prehashed, "Ed" = legacy
  const sigKeyId = sigRaw.subarray(2, 10);
  const signature = sigRaw.subarray(10, 74);

  if (!sigKeyId.equals(pubKeyId)) {
    console.error(
      `FAIL ${name}: signed by key ${keyIdHex(sigKeyId)}, but the app trusts ${keyIdHex(pubKeyId)}`
    );
    failed = true;
    continue;
  }
  if (!fs.existsSync(artifact)) {
    console.error(`FAIL ${name}: signature has no matching artifact`);
    failed = true;
    continue;
  }

  const content = fs.readFileSync(artifact);
  const message =
    algorithm === 'ED' ? crypto.createHash('blake2b512').update(content).digest() : content;
  if (crypto.verify(null, message, publicKey, signature)) {
    console.log(`ok   ${name} (key ${keyIdHex(sigKeyId)})`);
  } else {
    console.error(`FAIL ${name}: signature does not verify against the configured public key`);
    failed = true;
  }
}

process.exit(failed ? 1 : 0);
