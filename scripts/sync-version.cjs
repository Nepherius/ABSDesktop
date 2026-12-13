// Syncs version from package.json to tauri.conf.json, Cargo.toml, and PKGBUILD
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const packageJsonPath = path.join(root, 'package.json');
const tauriConfPath = path.join(root, 'src-tauri', 'tauri.conf.json');
const cargoTomlPath = path.join(root, 'src-tauri', 'Cargo.toml');
const pkgbuildPath = path.join(root, 'packaging', 'arch', 'PKGBUILD');

function writeIfChanged(file, next) {
  if (fs.readFileSync(file, 'utf8') !== next) {
    fs.writeFileSync(file, next);
  }
}

const pkg = JSON.parse(fs.readFileSync(packageJsonPath, 'utf8'));
const version = pkg.version;

// Update tauri.conf.json
// Edit the version line in place (instead of re-serializing the JSON) so unchanged builds never
// rewrite the file or fight with Prettier's formatting.
writeIfChanged(
  tauriConfPath,
  fs.readFileSync(tauriConfPath, 'utf8').replace(/("version"\s*:\s*)"[^"]*"/, `$1"${version}"`)
);

// Update Cargo.toml [package] version
// Only the [package] table's own `version = "..."` line (anchored at line start).
writeIfChanged(
  cargoTomlPath,
  fs
    .readFileSync(cargoTomlPath, 'utf8')
    .replace(/^version\s*=\s*"[^"]+"/m, `version = "${version}"`)
);

// Update this crate's own entry in Cargo.lock so builds don't leave it modified
const cargoLockPath = path.join(root, 'src-tauri', 'Cargo.lock');
if (fs.existsSync(cargoLockPath)) {
  writeIfChanged(
    cargoLockPath,
    fs
      .readFileSync(cargoLockPath, 'utf8')
      .replace(/(\[\[package\]\]\nname = "absdesktop"\nversion = )"[^"]+"/, `$1"${version}"`)
  );
}

// Update Arch Linux PKGBUILD
if (fs.existsSync(pkgbuildPath)) {
  writeIfChanged(
    pkgbuildPath,
    fs.readFileSync(pkgbuildPath, 'utf8').replace(/^pkgver=.+$/m, `pkgver=${version}`)
  );
}

console.log(
  `Synced version to ${version} in tauri.conf.json, Cargo.toml, Cargo.lock, and PKGBUILD.`
);
