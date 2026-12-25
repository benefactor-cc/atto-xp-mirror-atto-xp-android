import test from 'node:test';
import assert from 'node:assert/strict';
import {PermissionReference} from '../lib/permission_reference.mjs';

// Host-reference only: no Android Looper, JNI, emulator, device or compiled guest.
test('queued UI intent must recheck all grants at dispatch, not at enqueue', async () => {
  const authority = new PermissionReference(41, 7, 2);
  authority.refresh(true, true, true);
  assert.equal(authority.canUse(41, 7, 2), true);
  const afterDispatch = new Promise(resolve =>
    queueMicrotask(() => resolve(authority.canUse(41, 7, 2))));
  authority.refresh(false, true, true); // OS permission revoked before dispatch
  assert.equal(await afterDispatch, false);

  authority.refresh(true, true, true);
  const afterCapabilityRevoke = new Promise(resolve =>
    queueMicrotask(() => resolve(authority.canUse(41, 7, 2))));
  authority.refresh(true, true, false);
  assert.equal(await afterCapabilityRevoke, false);
});

test('close is a permanent terminal fence even if a stale OS event re-grants', async () => {
  const authority = new PermissionReference(13, 17, 19);
  authority.refresh(true, true, true);
  const pending = new Promise(resolve =>
    queueMicrotask(() => resolve(authority.canUse(13, 17, 19))));
  assert.equal(authority.close(), true);
  authority.refresh(true, true, true);
  assert.equal(await pending, false);
  assert.equal(authority.canUse(13, 17, 19), false);
  assert.equal(authority.close(), false);
});

test('same actor across different scenes or incarnations cannot reuse a grant', () => {
  const oldScene = new PermissionReference(1, 4, 11);
  const siblingScene = new PermissionReference(2, 4, 11);
  oldScene.refresh(true, true, true);
  siblingScene.refresh(true, true, true);
  assert.equal(oldScene.canUse(2, 4, 11), false);
  assert.equal(oldScene.canUse(1, 4, 12), false);
  assert.equal(oldScene.canUse(1, 5, 11), false);
  assert.equal(siblingScene.canUse(2, 4, 11), true);
  oldScene.close();
  assert.equal(siblingScene.canUse(2, 4, 11), true);
});

test('untrusted identity and grant shapes cannot manufacture authority', () => {
  for (const invalid of [0, -1, 1.5, Number.NaN, Infinity, 2 ** 53,
                         '1', 1n, null, undefined, {}, []]) {
    assert.throws(() => new PermissionReference(invalid, 2, 3), TypeError);
  }
  const authority = new PermissionReference(1, 2, 3);
  authority.refresh(true, true, true);
  for (const invalid of ['1', 1n, {}, null, undefined, Number.NaN]) {
    assert.equal(authority.canUse(invalid, 2, 3), false);
    assert.equal(authority.canUse(1, invalid, 3), false);
    assert.equal(authority.canUse(1, 2, invalid), false);
  }
  assert.throws(() => authority.refresh(1, true, true), TypeError);
  assert.throws(() => authority.refresh(true, 'true', true), TypeError);
});
