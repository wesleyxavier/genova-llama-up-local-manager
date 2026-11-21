import assert from 'node:assert/strict';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..', '..');
const fakeServerBin = path.join(rootDir, 'src-tauri', 'target', 'debug', 'fake_llama_server.exe');

async function findFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      if (!addr || typeof addr === 'string') {
        srv.close();
        reject(new Error('Failed to get free port'));
        return;
      }
      const p = addr.port;
      srv.close(() => resolve(p));
    });
  });
}

describe('Llama Server Manager Desktop E2E', () => {
  let tmpDir: string;
  let dummyModelPath: string;
  let testPort: number;

  before(async () => {
    tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'llama-mgr-e2e-models-'));
    dummyModelPath = path.join(tmpDir, 'test-model.gguf');
    fs.writeFileSync(dummyModelPath, Buffer.alloc(4096));
    testPort = await findFreePort();
    assert.ok(fs.existsSync(fakeServerBin), `Missing fake_llama_server.exe at ${fakeServerBin}`);
    // Explicitly bind active window handle so @wdio/tauri-service skips polling plugin:wdio|get_window_states
    const handle = await browser.getWindowHandle();
    await browser.switchToWindow(handle);
  });

  after(() => {
    try {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    } catch {
      // Ignore temp cleanup failures
    }
  });

  it('creates a CPU-only profile, activates fake_llama_server, streams shell logs, detects context overflow, and stops cleanly', async () => {
    const heading = await $('h1');
    await heading.waitForDisplayed({ timeout: 15000 });
    assert.match(await heading.getText(), /Instâncias do llama-server/);

    // Verify autostart is disabled by default in Settings
    const navSettings = await $('[data-testid="nav-settings"]');
    await navSettings.click();
    const autostartToggle = await $('[data-testid="toggle-autostart"]');
    await autostartToggle.waitForDisplayed();
    assert.equal(await autostartToggle.isSelected(), false);

    // Go to Profiles and create a custom Somente CPU profile (works even without physical GPU)
    const navProfiles = await $('[data-testid="nav-profiles"]');
    await navProfiles.click();

    const newBtn = await $('[data-testid="btn-new-profile"]');
    await newBtn.click();
    await browser.waitUntil(
      async () => (await $('[data-testid="input-profile-name"]').getValue()) === 'Novo Perfil',
      { timeout: 5000 },
    );

    await $('[data-testid="input-profile-name"]').setValue('E2E Fake Server');
    await $('[data-testid="input-executable-path"]').setValue(fakeServerBin);
    await $('[data-testid="input-model-path"]').setValue(dummyModelPath);
    await $('[data-testid="mode-cpu"]').click();
    await $('[data-testid="input-context-size"]').setValue('4096');
    await $('[data-testid="input-port"]').setValue(String(testPort));

    const previewCode = await $('[data-testid="command-preview-text"]');
    await browser.waitUntil(
      async () => (await previewCode.getText()).includes(`--port ${testPort}`),
      { timeout: 5000 },
    );
    assert.match(await previewCode.getText(), /-ngl 0/);

    await $('[data-testid="btn-save-and-start"]').click();

    // Verify instance reaches Active on the dashboard
    await $('[data-testid="nav-instances"]').waitForDisplayed();
    let lastBody = '';
    try {
      await browser.waitUntil(
        async () => {
          lastBody = await $('body').getText();
          return /E2E Fake Server/i.test(lastBody) && /Ativo \(CPU\)/i.test(lastBody);
        },
        { timeout: 15000 },
      );
    } catch {
      throw new Error(`Instance did not become Active via /health. Body was:\n${lastBody}`);
    }

    // Trigger context limit error against the running fake_llama_server
    const resp = await fetch(`http://127.0.0.1:${testPort}/trigger-context-error`, {
      method: 'POST',
    });
    assert.equal(resp.status, 400);

    // Verify priority context alert appears in UI
    const alertBanner = await $('[data-testid="alert-banner"]');
    await alertBanner.waitForDisplayed({ timeout: 5000 });
    assert.match(await alertBanner.getText(), /Estouro de Contexto/i);

    // Click "Ver Shell" inside the alert banner to jump directly to the affected instance's shell
    const verShellBtn = await alertBanner.$('button=Ver Shell');
    await verShellBtn.click();
    const terminalOut = await $('[data-testid="shell-terminal-output"]');
    await terminalOut.waitForDisplayed();
    await browser.waitUntil(
      async () => (await terminalOut.getText()).includes('CONTEXT_LIMIT_EXCEEDED'),
      { timeout: 5000 },
    );

    // Return to instances and stop cleanly
    await $('[data-testid="nav-instances"]').click();
    const stopBtn = await $('[data-testid^="btn-stop-"]');
    await stopBtn.waitForDisplayed();
    await stopBtn.click();

    await browser.waitUntil(
      async () => {
        const txt = await $('body').getText();
        return txt.includes('0 Ativa(s)');
      },
      { timeout: 8000 },
    );
  });
});
