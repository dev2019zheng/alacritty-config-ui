// Optional local Chromium design-only test. Requires playwright and Chromium.
// This never starts Alacritty or opens real configuration files.
const { chromium } = require('playwright');
const assert=require('node:assert/strict');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM_BIN||'/usr/bin/chromium',headless:true,args:['--no-sandbox']});
 try {
 const page=await browser.newPage({viewport:{width:1440,height:900}}); const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto(pathToFileURL(path.join(__dirname,'prototype.html')).href);
 const click=async id=>page.locator('#'+id).click();
 const txt=async id=>page.locator('#'+id).innerText();
 const disabled=async()=>page.locator('#save').isDisabled();
 assert(await disabled());
 assert.equal(await page.locator('#profile option').first().getAttribute('value'),'default');
 await click('manage');assert.equal(await page.locator('#remove').count(),0);assert.equal(await page.locator('#rename').count(),0);
 await click('launch');assert.match(await page.locator('dialog').innerText(),/原生默认发现/);assert.doesNotMatch(await page.locator('dialog').innerText(),/--config-file/);await click('modal-0');
 await click('default-fixture');assert.match(await txt('main'),/内置默认值/);assert(await disabled());
 await click('create-default');await click('modal-0');assert.match(await txt('main'),/内置默认值/);
 await click('create-default');await click('modal-1');assert.doesNotMatch(await page.locator('.profile-detail').innerText(),/使用 Alacritty 内置默认值/);
 await click('reset');await click('scan');assert.equal(await page.locator('.issue').count(),3);
 await page.locator('.issue').nth(1).locator('summary').click();await click('fix-1');assert(await page.locator('dialog').isVisible());await click('modal-0');assert(await disabled());
 await click('fix-1');await click('modal-1');assert(!(await disabled()));await click('save');await click('modal-0');assert(!(await disabled()));await click('save');await click('modal-1');assert(await disabled());
 await click('scan');assert.equal(await page.locator('.issue').count(),2);
 await click('appearance');assert(await disabled());assert.equal(await page.locator('html').getAttribute('data-theme'),'dark');
 await click('language');assert.match(await txt('saved-status'),/Saved/);await click('language');
 await page.locator('#profile').selectOption('presentation');assert.equal(await page.locator('#profile').inputValue(),'presentation');
 await page.locator('[data-page="themes"]').click();await page.locator('#auto-mode').selectOption('auto');assert(!(await disabled()));await click('preview-light');assert.match(await txt('preview'),/GitHub Light/);
 await click('save');await click('modal-1');assert(await disabled());
 await click('sysLight');assert.match(await txt('main'),/GitHub Light/);
 await click('sysDark');assert.match(await txt('preview'),/Catppuccin Mocha/);
 await click('pause');assert(!(await disabled()));await click('save');await click('modal-1');assert(await disabled());
 await click('sysLight');assert.match(await txt('preview'),/Catppuccin Mocha/);
 await click('pause');await click('save');await click('modal-1');assert.match(await txt('preview'),/GitHub Light/);
 await click('disable');await click('modal-2');assert(!(await disabled()));await click('save');await click('modal-1');assert(await disabled());
 await click('manage');await click('create');await page.locator('#name').fill('Demo task');await click('modal-1');assert.match(await txt('main'),/Demo task/);
 await page.locator('button[data-select]').filter({hasText:'Demo task'}).click();await click('rename');await page.locator('#newname').fill('Demo renamed');await click('modal-1');assert.match(await txt('main'),/Demo renamed/);
 await click('open-profile');assert.equal(await page.locator('#profile option:checked').innerText(),'Demo renamed');
 await page.locator('#size').fill('21');await page.locator('#size').press('Tab');assert(!(await disabled()));
 await page.locator('#profile').selectOption('work');await click('modal-0');assert.match(await page.locator('#profile option:checked').innerText(),/Demo renamed/);
 await click('launch');await click('modal-1');assert.match(await page.locator('dialog').innerText(),/alacritty --config-file/);await click('modal-1');assert(!(await disabled()));
 await page.locator('#profile').selectOption('work');await click('modal-1');assert(await disabled());
 await page.locator('[data-page="doctor"]').click();await click('migrate');await click('modal-1');await click('modal-1');assert.match(await txt('toast'),/另存副本/);assert.equal(await page.locator('#profile').inputValue(),'work');
 await click('appearance');assert.equal(await page.locator('html').getAttribute('data-theme'),'light');await click('scan');
 if(process.env.SHOT_DIR){await page.screenshot({path:path.join(process.env.SHOT_DIR,'v13-doctor.png'),fullPage:true});await page.locator('#profile').selectOption('presentation');await page.locator('[data-page="themes"]').click();await page.locator('#auto-mode').selectOption('auto');await page.screenshot({path:path.join(process.env.SHOT_DIR,'v13-auto.png'),fullPage:true});await click('manage');await page.screenshot({path:path.join(process.env.SHOT_DIR,'v13-profiles.png'),fullPage:true});}
 await page.setViewportSize({width:390,height:844}); assert(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth+2));assert.equal(errors.length,0,errors.join('\n')); console.log('PASS Doctor scan/filter/fix diff/cancel/save, independent appearance, Auto simulated system changes/pause/resume/disable, Profiles create/rename/switch dirty/launch, migration copies, responsive width, no JS errors. Design-only.');
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
