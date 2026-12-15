import assert from 'node:assert/strict';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..', '..');
const fakeServerBin = path.join(rootDir, 'src-tauri', 'target', 'debug', 'fake_llama_server.exe');

async function findFreePort(preferredPort?: number): Promise<number> {
  const tryListen = (port: number): Promise<number> =>
    new Promise((resolve, reject) => {
      const srv = net.createServer();
      srv.once('error', reject);
      srv.listen(port, '127.0.0.1', () => {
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

  if (preferredPort !== undefined) {
    try {
      return await tryListen(preferredPort);
    } catch {
      // Fall back to an ephemeral port if the preferred port is occupied
    }
  }
  return tryListen(0);
}

interface LocalApiProfileStatus {
  id: string;
  slug: string;
  name: string;
  role: string;
  status: string;
  status_pt: string;
  port: number;
  pid: number | null;
}

interface LocalApiStatusResponse {
  principal: string;
  active_principal: LocalApiProfileStatus | null;
  profiles: LocalApiProfileStatus[];
}

interface LocalApiStartResponse {
  ok: boolean;
  started_profile: {
    id: string;
    slug: string;
    name: string;
    port: number;
    status: string;
  };
  stopped_profile: unknown;
}

interface LocalApiStopResponse {
  ok: boolean;
  profile: {
    id: string;
    slug: string;
    name: string;
    status: string;
  };
  already_stopped: boolean;
}

describe('Llama Server Manager Desktop E2E', () => {
  let tmpDir: string;
  let dummyModelPath: string;
  let testPort: number;
  let createdProfileId = '';
  let createdProfileSlug = '';

  async function createCpuFakeProfile(
    name: string,
    slug: string,
    port: number,
  ): Promise<{ id: string; slug: string }> {
    await $('[data-testid="nav-profiles"]').click();
    await $('[data-testid="profiles-view"]').waitForDisplayed({ timeout: 5000 });
    await $('[data-testid="profile-editor"]').waitForDisplayed({ timeout: 5000 });

    await $('[data-testid="btn-new-profile"]').click();
    await browser.waitUntil(
      async () => (await $('[data-testid="input-profile-name"]').getValue()) === 'Novo Perfil',
      { timeout: 5000 },
    );

    await $('[data-testid="input-profile-name"]').setValue(name);
    await $('[data-testid="input-profile-slug"]').setValue(slug);

    const overrideBtn = await $('[data-testid="btn-override-executable"]');
    if (await overrideBtn.isDisplayed()) {
      await overrideBtn.click();
    }
    const exeInput = await $('[data-testid="input-executable-path"]');
    await exeInput.waitForDisplayed({ timeout: 5000 });
    await exeInput.setValue(fakeServerBin);

    await $('[data-testid="input-model-path"]').setValue(dummyModelPath);
    await $('[data-testid="mode-cpu"]').click();
    await $('[data-testid="input-context-size"]').setValue('4096');
    await $('[data-testid="input-port"]').setValue(String(port));

    const previewCode = await $('[data-testid="command-preview-text"]');
    await browser.waitUntil(
      async () => {
        const text = await previewCode.getText();
        return text.includes(`--port ${port}`) && text.includes('-ngl 0');
      },
      { timeout: 5000 },
    );

    await $('[data-testid="btn-save-profile"]').click();

    const selector = await $('[data-testid="profile-selector"]');
    let savedId = '';
    await browser.waitUntil(
      async () => {
        const val = await selector.getValue();
        if (val && val !== '__new__' && val !== 'default') {
          savedId = val;
          return true;
        }
        return false;
      },
      { timeout: 5000 },
    );

    const savedSlug = await $('[data-testid="input-profile-slug"]').getValue();
    return { id: savedId, slug: savedSlug || slug };
  }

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
    const topNav = await $('[data-testid="top-nav"]');
    await topNav.waitForDisplayed({ timeout: 15000 });

    const heading = await $('h1');
    await heading.waitForDisplayed({ timeout: 15000 });
    assert.equal((await heading.getText()).trim(), 'Instâncias');

    // Verify autostart is disabled by default in Settings
    await $('[data-testid="nav-settings"]').click();
    await $('[data-testid="settings-view"]').waitForDisplayed({ timeout: 5000 });
    const autostartToggle = await $('[data-testid="toggle-autostart"]');
    await autostartToggle.waitForDisplayed();
    assert.equal(await autostartToggle.isSelected(), false);

    // Go to Profiles and create a custom Somente CPU profile (works even without physical GPU)
    const created = await createCpuFakeProfile('E2E Fake Server', 'e2e-fake-server', testPort);
    createdProfileId = created.id;
    createdProfileSlug = created.slug;

    // Return to Instances via top-nav-bar and start the newly saved profile
    await $('[data-testid="nav-instances"]').click();
    const row = await $(`[data-testid="instance-row-${createdProfileId}"]`);
    await row.waitForDisplayed({ timeout: 5000 });
    const startBtn = await $(`[data-testid="btn-start-${createdProfileId}"]`);
    await startBtn.waitForDisplayed({ timeout: 5000 });
    await startBtn.click();

    // Verify instance reaches Active (CPU) on the dashboard
    const statusPill = await $(`[data-testid="instance-status-${createdProfileId}"]`);
    let lastStatus = '';
    try {
      await browser.waitUntil(
        async () => {
          lastStatus = await statusPill.getText();
          return /Ativo \(CPU\)/i.test(lastStatus);
        },
        { timeout: 15000 },
      );
    } catch {
      throw new Error(
        `Instance ${createdProfileId} did not become Active via /health. Status was: "${lastStatus}"`,
      );
    }

    // Trigger context limit error against the running fake_llama_server
    const resp = await fetch(`http://127.0.0.1:${testPort}/trigger-context-error`, {
      method: 'POST',
    });
    assert.equal(resp.status, 400);

    // Verify priority context alert appears in UI
    const bell = await $('[data-testid="btn-notifications"]');
    await bell.waitForDisplayed({ timeout: 5000 });
    await $('[data-testid="notifications-badge"]').waitForDisplayed({ timeout: 5000 });
    await bell.click();
    const alertBanner = await $('[data-testid="alert-item"]');
    await alertBanner.waitForDisplayed({ timeout: 5000 });
    assert.match(await alertBanner.getText(), /Estouro de Contexto/i);

    // Click "Ver Shell" inside the notification to jump directly to the affected instance's shell
    const verShellBtn = await alertBanner.$('button=Ver Shell');
    await verShellBtn.click();

    await $('[data-testid="shell-view"]').waitForDisplayed({ timeout: 5000 });
    assert.equal(await $('[data-testid="nav-shell"]').getAttribute('aria-selected'), 'true');
    const terminalOut = await $('[data-testid="shell-terminal-output"]');
    await terminalOut.waitForDisplayed({ timeout: 5000 });
    await browser.waitUntil(
      async () => (await terminalOut.getText()).includes('CONTEXT_LIMIT_EXCEEDED'),
      { timeout: 5000 },
    );

    // O viewport virtualizado precisa ser um contêiner de rolagem com altura definida,
    // preenchendo toda a área do terminal (regressão: logs sem scroll).
    const layout = await browser.execute(() => {
      const vp = document.querySelector('[data-testid="shell-viewport"]') as HTMLElement | null;
      const parent = vp?.parentElement as HTMLElement | null;
      if (!vp || !parent) return null;
      const cs = getComputedStyle(vp);
      return {
        overflowY: cs.overflowY,
        height: vp.offsetHeight,
        parentHeight: parent.clientHeight,
      };
    });
    assert.ok(layout, 'shell-viewport não encontrado');
    assert.match(layout.overflowY, /auto|scroll/);
    assert.ok(layout.height >= 280, `viewport sem altura útil: ${layout.height}px`);
    assert.equal(layout.height, layout.parentHeight);

    // Return to instances and stop cleanly
    await $('[data-testid="nav-instances"]').click();
    const stopBtn = await $(`[data-testid="btn-stop-${createdProfileId}"]`);
    await stopBtn.waitForDisplayed({ timeout: 5000 });
    await stopBtn.click();

    await browser.waitUntil(
      async () => {
        const statusText = await statusPill.getText();
        const bodyText = await $('body').getText();
        return /Parado/i.test(statusText) && bodyText.includes('0 ativas');
      },
      { timeout: 8000 },
    );
  });

  it('enables the local loopback API in settings and controls an instance via HTTP endpoints', async () => {
    if (!createdProfileId || !createdProfileSlug) {
      const created = await createCpuFakeProfile('E2E Local API Server', 'e2e-local-api', testPort);
      createdProfileId = created.id;
      createdProfileSlug = created.slug;
    }

    const localApiPort = await findFreePort(11449);

    // Open Settings, enable local API, configure port, and save
    await $('[data-testid="nav-settings"]').click();
    await $('[data-testid="settings-view"]').waitForDisplayed({ timeout: 5000 });

    const localApiToggle = await $('[data-testid="toggle-local-api"]');
    await localApiToggle.waitForDisplayed({ timeout: 5000 });
    if (!(await localApiToggle.isSelected())) {
      await localApiToggle.click();
    }
    await browser.waitUntil(async () => localApiToggle.isSelected(), { timeout: 3000 });

    const localApiPortInput = await $('[data-testid="input-local-api-port"]');
    await localApiPortInput.setValue(String(localApiPort));

    await $('[data-testid="btn-save-settings"]').click();

    // Wait until local loopback API responds to GET /status
    let initialStatusRes: Response | null = null;
    await browser.waitUntil(
      async () => {
        try {
          const res = await fetch(`http://127.0.0.1:${localApiPort}/status`);
          if (res.status === 200) {
            initialStatusRes = res;
            return true;
          }
          return false;
        } catch {
          return false;
        }
      },
      { timeout: 8000, timeoutMsg: `Local API did not bind on 127.0.0.1:${localApiPort}` },
    );

    assert.ok(initialStatusRes);
    const initialStatus = (await initialStatusRes!.json()) as LocalApiStatusResponse;
    assert.equal(initialStatus.principal, 'parado');
    assert.equal(initialStatus.active_principal, null);
    assert.ok(
      initialStatus.profiles.some(
        (p) =>
          p.id === createdProfileId &&
          p.slug === createdProfileSlug &&
          p.status === 'stopped' &&
          p.status_pt === 'parado',
      ),
    );

    // Start the profile via POST /start/{slug}
    const startRes = await fetch(`http://127.0.0.1:${localApiPort}/start/${createdProfileSlug}`, {
      method: 'POST',
    });
    assert.equal(startRes.status, 200);
    const startJson = (await startRes.json()) as LocalApiStartResponse;
    assert.equal(startJson.ok, true);
    assert.equal(startJson.started_profile.id, createdProfileId);
    assert.equal(startJson.started_profile.slug, createdProfileSlug);
    assert.equal(startJson.started_profile.port, testPort);

    // Poll GET /status until fake_llama_server passes /health and becomes active
    await browser.waitUntil(
      async () => {
        const res = await fetch(`http://127.0.0.1:${localApiPort}/status`);
        if (res.status !== 200) return false;
        const body = (await res.json()) as LocalApiStatusResponse;
        const profile = body.profiles.find((p) => p.id === createdProfileId);
        return (
          body.principal === 'ativo' &&
          body.active_principal?.id === createdProfileId &&
          profile?.status === 'active' &&
          profile?.status_pt === 'ativo'
        );
      },
      { timeout: 15000, timeoutMsg: 'Profile started via local API did not reach active status' },
    );

    // Stop the profile via POST /stop/{slug}
    const stopRes = await fetch(`http://127.0.0.1:${localApiPort}/stop/${createdProfileSlug}`, {
      method: 'POST',
    });
    assert.equal(stopRes.status, 200);
    const stopJson = (await stopRes.json()) as LocalApiStopResponse;
    assert.equal(stopJson.ok, true);
    assert.equal(stopJson.already_stopped, false);
    assert.equal(stopJson.profile.id, createdProfileId);
    assert.equal(stopJson.profile.slug, createdProfileSlug);
    assert.equal(stopJson.profile.status, 'stopped');

    // Confirm final GET /status shows stopped
    const finalStatusRes = await fetch(`http://127.0.0.1:${localApiPort}/status`);
    assert.equal(finalStatusRes.status, 200);
    const finalStatus = (await finalStatusRes.json()) as LocalApiStatusResponse;
    assert.equal(finalStatus.principal, 'parado');
    assert.equal(finalStatus.active_principal, null);
  });
});
