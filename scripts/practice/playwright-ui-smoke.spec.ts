import { expect, test } from '@playwright/test';

const BASE_URL = process.env.TESTPOD_URL || 'https://localhost:8443';

test.use({ ignoreHTTPSErrors: true });

test.describe('TestPod UI Automation Smoke Suite', () => {
  test('Navigation, Forms, Controls, Alerts, Nested Iframes, Popups, Shadow DOM', async ({
    page,
    context,
  }) => {
    await page.goto(BASE_URL);
    await expect(page.getByTestId('dashboard-heading')).toBeVisible();
    await expect(page.getByTestId('backend-health-badge')).toHaveText('healthy');

    // 1. Forms & Textboxes
    await page.getByTestId('nav-forms').click();
    await page.getByTestId('input-fullname').fill('Grace Hopper');
    await page.getByTestId('input-password').fill('Compiler1952!');
    await page.getByTestId('input-email').fill('grace@testpod.local');
    await page.getByTestId('otp-digit-0').fill('1');
    await page.getByTestId('otp-digit-1').fill('2');
    await page.getByTestId('btn-submit-forms').click();
    await expect(page.getByTestId('form-submit-output')).toContainText('Grace Hopper');

    // 2. Radios, Checkboxes & Cascading Dropdowns
    await page.getByTestId('nav-controls').click();
    await page.getByTestId('radio-env-production').check();
    await page.getByTestId('checkbox-perm-write').check();
    await page.getByTestId('cascade-country').selectOption('India');
    await expect(page.getByTestId('cascade-state')).toHaveValue('Telangana');

    // 3. Native Alert / Confirm / Prompt & Modal Windows
    await page.getByTestId('nav-dialogs').click();
    page.once('dialog', async (dialog) => {
      expect(dialog.type()).toBe('prompt');
      await dialog.accept('playwright-ok');
    });
    await page.getByTestId('btn-native-prompt').click();
    await expect(page.getByTestId('native-dialog-result')).toContainText('playwright-ok');

    // 4. Nested Iframes & Popup Window Handling
    await page.getByTestId('nav-frames').click();
    const level1Frame = page.frameLocator('[data-testid="iframe-level-1"]');
    const level2Frame = level1Frame.frameLocator('[data-testid="iframe-level-2"]');
    await level2Frame.getByTestId('nested-iframe-btn').click();
    await expect(level2Frame.getByTestId('nested-iframe-count')).toHaveText('1');

    const [popup] = await Promise.all([
      context.waitForEvent('page'),
      page.getByTestId('btn-open-popup').click(),
    ]);
    await popup.waitForLoadState();
    await popup.getByTestId('btn-popup-send-opener').click();
    await popup.close();
    await expect(page.getByTestId('popup-message-log')).toContainText('Approved from popup');

    // 5. Open Shadow DOM Interaction
    await page.getByTestId('nav-interactions').click();
    await page.getByTestId('shadow-open-input').fill('Shadow Pierce OK');
    await page.getByTestId('shadow-open-btn').click();
    await expect(page.getByTestId('shadow-open-output')).toContainText('Shadow Pierce OK');
  });
});
