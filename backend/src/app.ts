import fastify, { type FastifyInstance } from 'fastify';
import helmet from '@fastify/helmet';
import cors from '@fastify/cors';
import rateLimit from '@fastify/rate-limit';
import { getEnv } from './config/index.js';
import { purposeSeparatedHash } from './security/index.js';
import { requestIdMiddleware, errorHandler } from './api/middleware/index.js';
import { apiV1Routes } from './api/routes/index.js';

// The current database client stores records in process memory. This guard must
// remain until a verified PostgreSQL adapter replaces it for production.
function requirePersistentDatabaseForProduction(): void {
  if (getEnv().NODE_ENV === 'production') {
    throw new Error('Persistent database adapter is required before production startup.');
  }
}

export async function buildApp(): Promise<FastifyInstance> {
  const env = getEnv();
  requirePersistentDatabaseForProduction();

  const app = fastify({
    logger: false, // Use our sanitized structured logger
    bodyLimit: 10 * 1024 * 1024, // 10MB maximum request size limit
    trustProxy: false
  });

  // 1. Security Headers (Helmet)
  await app.register(helmet, {
    contentSecurityPolicy: {
      directives: {
        defaultSrc: ["'self'"],
        baseUri: ["'self'"],
        formAction: ["'self'"],
        scriptSrc: ["'self'"],
        styleSrc: ["'self'", "'unsafe-inline'"],
        imgSrc: ["'self'", 'data:'],
        connectSrc: ["'self'"],
        fontSrc: ["'self'"],
        objectSrc: ["'none'"],
        frameAncestors: ["'none'"],
        upgradeInsecureRequests: env.NODE_ENV === 'production' ? [] : null
      }
    },
    hsts: env.NODE_ENV === 'production' ? { maxAge: 31536000, includeSubDomains: true, preload: true } : false,
    xContentTypeOptions: true,
    referrerPolicy: { policy: 'same-origin' }
  });

  // 2. Strict CORS (No wildcard with credentials)
  await app.register(cors, {
    origin: (origin, cb) => {
      // Allow requests with no origin (mobile apps, server-to-server)
      if (!origin) return cb(null, true);
      const allowed = env.CORS_ORIGIN.split(',').map(s => s.trim());
      const isDevLocal = env.NODE_ENV !== 'production' && /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin);
      if (allowed.includes(origin) || isDevLocal) {
        cb(null, true);
      } else {
        cb(null, false);
      }
    },
    credentials: true,
    methods: ['GET', 'POST', 'PATCH', 'PUT', 'DELETE', 'OPTIONS']
  });

  // 3. Request ID middleware
  app.addHook('onRequest', requestIdMiddleware);

  // 4. API Search Indexing & Strict Anti-Caching Protection
  app.addHook('onSend', async (_req, reply, payload) => {
    reply.header('x-robots-tag', 'noindex, nofollow, noarchive');
    reply.header('cache-control', 'private, no-store, no-cache, must-revalidate');
    reply.header('pragma', 'no-cache');
    reply.header('expires', '0');
    return payload;
  });

  // 5. Safe Error Handler
  app.setErrorHandler(errorHandler);

  // Limit all API traffic before body parsing/auth, without replacing the
  // stricter route-specific policies on auth, uploads and other sensitive routes.
  // Use the direct peer (trustProxy is off). This process-local limit is
  // only a backstop, not a substitute for rate limiting at the proxy edge.
  await app.register(rateLimit, {
    global: true,
    hook: 'onRequest',
    max: 120,
    timeWindow: 60_000,
    keyGenerator: (request) => purposeSeparatedHash('ip_rate_limit', request.ip),
    errorResponseBuilder: (_request, context) => Object.assign(
      new Error(`Too many requests. Please try again in ${context.after}.`),
      { statusCode: context.statusCode, code: 'RATE_LIMIT_EXCEEDED' }
    )
  });

  // 6. Health probe (not subject to the API quota)
  app.get('/healthz', { config: { rateLimit: false } }, async (_req, reply) => {
    return reply.status(200).send({
      status: 'ok'
    });
  });

  // 7. Register API v1 Routes
  await app.register(apiV1Routes, { prefix: '/api/v1' });

  return app;
}
