import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const isolatedAppData = fs.mkdtempSync(path.join(os.tmpdir(), 'llama-mgr-e2e-appdata-'));

// Run the Tauri app against an isolated %APPDATA% during E2E tests
process.env['APPDATA'] = isolatedAppData;

const debugApp = path.join(rootDir, 'src-tauri', 'target', 'debug', 'llama-server-manager.exe');
const releaseApp = path.join(rootDir, 'src-tauri', 'target', 'release', 'llama-server-manager.exe');
const appBinaryPath = fs.existsSync(debugApp) ? debugApp : releaseApp;

export const config = {
  specs: [path.join(__dirname, 'specs', '*.e2e.ts')],
  maxInstances: 1,
  capabilities: [
    {
      browserName: 'tauri',
      'tauri:options': {
        application: appBinaryPath,
      },
    },
  ],
  services: [
    [
      '@wdio/tauri-service',
      {
        driverProvider: 'external',
        autoInstallTauriDriver: true,
        autoDownloadEdgeDriver: true,
        appBinaryPath,
        captureBackendLogs: false,
        captureFrontendLogs: false,
      },
    ],
  ],
  framework: 'mocha',
  logLevel: 'warn',
  reporters: ['spec'],
  mochaOpts: {
    ui: 'bdd',
    timeout: 60000,
  },
  onComplete: () => {
    try {
      fs.rmSync(isolatedAppData, { recursive: true, force: true });
    } catch {
      // Ignore cleanup errors if Windows file lock releases slightly later
    }
  },
};
