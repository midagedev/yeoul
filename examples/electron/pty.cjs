// node-pty 1.1.0 comes without the right to run its helper on macOS, and then says `posix_spawnp failed`.
const { chmodSync, existsSync } = require('node:fs')
for (const processor of ['arm64', 'x64']) {
  const helper = `${__dirname}/node_modules/node-pty/prebuilds/darwin-${processor}/spawn-helper`
  if (existsSync(helper)) chmodSync(helper, 0o755)
}
