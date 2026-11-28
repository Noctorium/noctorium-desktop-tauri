// Puts Noctorium's engine -- the packaged Noctorium CLI for this computer -- in engine/, which the build ships
// inside the app. Either from a folder (`--from <path to noctorium-cli>`, as a release builds it beside this), or the
// CLI archive of a release on GitHub (`--tag v0.43.0`; the latest when none is named).
//
//   node scripts/fetch-engine.js [--from <folder> | --tag <tag>]

const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const engine = path.join(__dirname, '..', 'engine');  // bundled by src-tauri/tauri.conf.json's resources
const argument = (name) => {
  const at = process.argv.indexOf(name);
  return at >= 0 ? process.argv[at + 1] : undefined;
};

function platformName() {
  if (process.platform === 'win32') return 'windows-x64';
  if (process.platform === 'darwin') return process.arch === 'arm64' ? 'macos-arm64' : 'macos-x64';
  return 'linux-x64';
}

/** The folder holding the launcher: the one at the top of an unpacked archive, or the folder itself. */
function engineRoot(folder) {
  const launcher = process.platform === 'win32' ? 'noctorium.exe' : path.join('bin', 'noctorium');
  if (fs.existsSync(path.join(folder, launcher))) return folder;
  for (const name of fs.readdirSync(folder)) {
    const inner = path.join(folder, name);
    if (fs.statSync(inner).isDirectory() && fs.existsSync(path.join(inner, launcher))) return inner;
  }
  throw new Error(`No ${launcher} in ${folder}.`);
}

async function main() {
  fs.rmSync(engine, { recursive: true, force: true });
  const from = argument('--from');
  if (from) {
    fs.cpSync(engineRoot(path.resolve(from)), engine, { recursive: true, verbatimSymlinks: true });
    console.log(`Engine copied from ${from}.`);
    return;
  }
  const tag = argument('--tag');
  const api = `https://api.github.com/repos/Noctorium/Noctorium-Installer/releases/${tag ? `tags/${tag}` : 'latest'}`;
  const release = await (await fetch(api, { headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'noctorium-tauri-build' } })).json();
  const wanted = new RegExp(`^noctorium-cli-.*-${platformName()}\\.(zip|tar\\.gz)$`);
  const asset = (release.assets || []).find((a) => wanted.test(a.name));
  if (!asset) throw new Error(`No Noctorium CLI for ${platformName()} in ${release.tag_name || api}.`);
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'noctorium-engine-'));
  const archive = path.join(work, asset.name);
  fs.writeFileSync(archive, Buffer.from(await (await fetch(asset.browser_download_url)).arrayBuffer()));
  const unpacked = path.join(work, 'unpacked');
  fs.mkdirSync(unpacked);
  // tar reads zips too on Windows 10 and later, and on every Mac.
  execFileSync('tar', ['-xf', archive, '-C', unpacked]);
  fs.cpSync(engineRoot(unpacked), engine, { recursive: true, verbatimSymlinks: true });
  console.log(`Engine from ${asset.name} (${release.tag_name}).`);
}

main().catch((error) => {
  console.error(error.message);
  process.exit(1);
});
