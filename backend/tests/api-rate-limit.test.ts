import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildApp } from '../src/app.js';
import { AuthService } from '../src/auth/index.js';
import { db } from '../src/database/index.js';

test('API shares its limit across routes and preserves authentication and health probes', async () => {
  const app = await buildApp();
  try {
    const user = await AuthService.register({
      email: 'rate_limit_control@example.com',
      password: 'Password123!',
      displayName: 'Rate Limit Control'
    });
    const headers = { authorization: `Bearer ${user.token}` };
    const remoteAddress = '192.0.2.10';
    const urls = ['/api/v1/profile', '/api/v1/moods', '/api/v1/periods', '/api/v1/journal'];
    for (let i = 0; i < 120; i++) {
      const response = await app.inject({ method: 'GET', url: urls[i % urls.length], headers, remoteAddress });
      assert.equal(response.statusCode, 200);
    }

    const last = await app.inject({
      method: 'GET',
      url: '/api/v1/profile',
      headers: { ...headers, 'x-forwarded-for': '198.51.100.11' },
      remoteAddress
    });
    assert.equal(last.statusCode, 429);
    assert.equal(last.json().error.code, 'RATE_LIMIT_EXCEEDED');
    assert.ok(Number(last.headers['retry-after']) > 0);
    assert.equal(last.headers['x-ratelimit-remaining'], '0');

    for (const [method, url] of [
      ['POST', '/api/v1/auth/otp/request'],
      ['POST', '/api/v1/uploads/inspect'],
      ['GET', '/api/v1/audit/logs'],
      ['GET', '/api/v1/account/export'],
      ['POST', '/api/v1/ai/chat']
    ] as const) {
      const response = await app.inject({ method, url, headers, remoteAddress });
      assert.equal(response.statusCode, 429, url);
      assert.equal(response.json().error.code, 'RATE_LIMIT_EXCEEDED');
    }

    const other = '192.0.2.11';
    assert.equal((await app.inject({ url: urls[0], headers, remoteAddress: other })).statusCode, 200);
    assert.equal((await app.inject({ url: urls[0], remoteAddress: other })).statusCode, 401);
    assert.equal((await app.inject({ url: '/healthz', remoteAddress })).statusCode, 200);
  } finally {
    await app.close();
    db.reset();
  }
});
