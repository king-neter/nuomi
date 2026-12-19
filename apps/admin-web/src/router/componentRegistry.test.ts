import { describe, expect, it } from 'vitest';
import { DashboardPage } from '../pages/DashboardPage';
import { resolveAdminComponent } from './componentRegistry';

describe('resolveAdminComponent', () => {
  it('resolves a registered whitelisted component key', () => {
    expect(resolveAdminComponent('admin.dashboard')).toBe(DashboardPage);
  });

  it('rejects unknown, empty, and prototype-chain keys', () => {
    expect(resolveAdminComponent(null)).toBeNull();
    expect(resolveAdminComponent(undefined)).toBeNull();
    expect(resolveAdminComponent('')).toBeNull();
    expect(resolveAdminComponent('../pages/SecretPage')).toBeNull();
    expect(resolveAdminComponent('toString')).toBeNull();
    expect(resolveAdminComponent('constructor')).toBeNull();
    expect(resolveAdminComponent('__proto__')).toBeNull();
  });
});
