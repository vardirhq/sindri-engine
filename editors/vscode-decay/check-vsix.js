// Checks a packaged VSIX, not the source tree: that extension.js loads, so a
// runtime dependency missing from the package fails here instead of silently
// disabling the language server in VS Code while highlighting keeps working;
// and that the server packed beside it runs, follows an edit and completes from
// the project it was opened on.
const assert = require('assert');
const fs = require('fs');
const Module = require('module');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { spawn } = require('child_process');
const { pathToFileURL } = require('url');

function extract(vsix, destination) {
  const zip = fs.readFileSync(vsix);
  const end = zip.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  assert.ok(end >= 0, `${vsix} is not a zip archive`);
  const count = zip.readUInt16LE(end + 10);
  let entry = zip.readUInt32LE(end + 16);
  for (let index = 0; index < count; index += 1) {
    const method = zip.readUInt16LE(entry + 10);
    const size = zip.readUInt32LE(entry + 20);
    const nameLength = zip.readUInt16LE(entry + 28);
    const extraLength = zip.readUInt16LE(entry + 30);
    const commentLength = zip.readUInt16LE(entry + 32);
    const local = zip.readUInt32LE(entry + 42);
    const name = zip.toString('utf8', entry + 46, entry + 46 + nameLength);
    entry += 46 + nameLength + extraLength + commentLength;
    if (name.endsWith('/')) continue;
    const start = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28);
    const data = zip.subarray(start, start + size);
    const target = path.join(destination, name);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, method === 8 ? zlib.inflateRawSync(data) : data);
  }
}

async function talkToServer(extension, project) {
  const { serverCommand, ensureExecutable } = require(path.join(extension, 'server.js'));
  const command = serverCommand(undefined, {}, extension);
  assert.ok(command.startsWith(extension), `the package has no server of its own: ${command}`);
  ensureExecutable(command);

  // The client's own transport, from the package as well.
  const client = path.dirname(require.resolve('vscode-languageclient/package.json', { paths: [extension] }));
  const rpc = require(require.resolve('vscode-jsonrpc/node', { paths: [client] }));

  fs.mkdirSync(path.join(project, 'assets', 'audio'), { recursive: true });
  fs.writeFileSync(path.join(project, 'sindri.toml'), '');
  fs.writeFileSync(path.join(project, 'assets', 'audio', 'bell.wav'), '');
  const uri = pathToFileURL(path.join(project, 'assets', 'bell.decay')).href;

  const server = spawn(command, [], { stdio: ['pipe', 'pipe', 'inherit'] });
  const exited = new Promise((resolve, reject) => {
    server.once('error', reject);
    server.once('exit', resolve);
  });
  exited.catch(() => {});
  const connection = rpc.createMessageConnection(
    new rpc.StreamMessageReader(server.stdout),
    new rpc.StreamMessageWriter(server.stdin)
  );
  const published = [];
  let arrived = () => {};
  connection.onNotification('textDocument/publishDiagnostics', ({ diagnostics }) => {
    published.push(diagnostics.map(({ code }) => code));
    arrived();
  });
  const nextDiagnostics = async () => {
    while (published.length === 0) await new Promise(resolve => { arrived = resolve; });
    return published.shift();
  };
  connection.listen();

  const text = body => `script Bell { fn update(dt: number) { ${body} } }`;
  const conversation = async () => {
    const { capabilities } = await connection.sendRequest('initialize', {
      processId: process.pid, rootUri: pathToFileURL(project).href, capabilities: {}
    });
    assert.ok(capabilities.completionProvider);
    await connection.sendNotification('initialized', {});

    const wrong = text('let on: bool = 1.0;');
    await connection.sendNotification('textDocument/didOpen', {
      textDocument: { uri, languageId: 'decay', version: 1, text: wrong }
    });
    assert.deepStrictEqual(await nextDiagnostics(), ['decay-semantic/type-mismatch']);
    const right = text('Audio.play("audio/bell.wav", 1.0);');
    await connection.sendNotification('textDocument/didChange', {
      textDocument: { uri, version: 2 }, contentChanges: [{ text: right }]
    });
    assert.deepStrictEqual(await nextDiagnostics(), []);

    const offered = await connection.sendRequest('textDocument/completion', {
      textDocument: { uri }, position: { line: 0, character: right.indexOf('audio/') }
    });
    assert.deepStrictEqual(offered.map(({ label }) => label), ['audio/bell.wav']);

    await connection.sendRequest('shutdown');
    await connection.sendNotification('exit');
    assert.strictEqual(await exited, 0);
  };
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error('the packaged server did not answer in 30s')), 30000);
  });
  try {
    // A crash ends the wait at once; a clean exit is the conversation's end.
    const crashed = exited.then(code => {
      if (code !== 0) throw new Error(`the packaged server exited with ${code}`);
      return new Promise(() => {});
    });
    await Promise.race([conversation(), crashed, late]);
  } finally {
    clearTimeout(timer);
    connection.dispose();
    server.kill();
  }
}

const vsix = path.resolve(process.argv[2] || 'sindri-decay.vsix');
const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'decay vsix '));

async function main() {
  extract(vsix, temporary);
  const stub = path.join(temporary, 'vscode-stub.js');
  // Every vscode API member is a constructible, callable placeholder: loading
  // only needs the module graph to resolve, not a working editor.
  fs.writeFileSync(stub, `const stub = new Proxy(function () {}, {
  get: (target, key) => key === '__esModule' ? false : stub,
  apply: () => stub,
  construct: () => stub
});
module.exports = stub;
`);
  const resolve = Module._resolveFilename;
  Module._resolveFilename = function (request, ...rest) {
    return request === 'vscode' ? stub : resolve.call(this, request, ...rest);
  };
  const extension = require(path.join(temporary, 'extension', 'extension.js'));
  assert.strictEqual(typeof extension.activate, 'function');
  console.log(`Packaged Decay extension loads from ${path.basename(vsix)}`);
  await talkToServer(path.join(temporary, 'extension'), path.join(temporary, 'my game'));
  console.log('Packaged Decay server checks an edit and completes from its project');
}

main()
  .catch(error => {
    console.error(error);
    process.exitCode = 1;
  })
  .finally(() => fs.rmSync(temporary, { recursive: true, force: true, maxRetries: 5 }));
