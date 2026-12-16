import { parseFragment, type DefaultTreeAdapterTypes } from 'parse5';

/**
 * LunaCare Defensive XSS Mitigation & Safe URL Validation Utilities
 * 
 * Provides defense-in-depth protections:
 * 1. Strict URL scheme validation (rejects javascript:, vbscript:, data:, file:, etc.)
 * 2. Context-aware HTML entity escaping (defends against reflected and stored HTML injection)
 * 3. User profile bio sanitization
 * 4. Untrusted AI output sanitization
 * 5. SVG security inspection
 */

const DANGEROUS_SCHEMES = new Set([
  'javascript',
  'vbscript',
  'data',
  'blob',
  'file',
  'about'
]);

/**
 * Escapes untrusted text for safe insertion into HTML contexts.
 * Encodes &, <, >, ", ', /, and ` into their corresponding HTML entities.
 */
export function escapeHtml(input: string): string {
  if (typeof input !== 'string') return '';
  return input
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#x27;')
    .replace(/\//g, '&#x2F;')
    .replace(/`/g, '&#x60;');
}

/**
 * Validates that a URL is safe to use in href, src, or redirect contexts.
 * Strictly disallows javascript:, data:, vbscript:, and unapproved schemes.
 */
export function isSafeUrl(url: string, options: { allowHttpInDev?: boolean } = {}): boolean {
  if (typeof url !== 'string') return false;

  const trimmed = url.trim();
  if (!trimmed || trimmed.length > 2048) return false;

  // Reject ASCII control characters and whitespace within the URL
  // eslint-disable-next-line no-control-regex
  if (/[\x00-\x1F\x7F\s]/.test(trimmed)) return false;

  // Reject protocol-relative URLs (e.g., //attacker.com)
  if (trimmed.startsWith('//')) return false;

  // Check for scheme
  const schemeMatch = /^([a-zA-Z][a-zA-Z0-9+.-]*):/.exec(trimmed);
  if (schemeMatch) {
    const scheme = schemeMatch[1]!.toLowerCase();
    if (DANGEROUS_SCHEMES.has(scheme)) {
      return false;
    }

    if (scheme === 'https') {
      try {
        const parsed = new URL(trimmed);
        return parsed.protocol === 'https:';
      } catch {
        return false;
      }
    }

    if (scheme === 'http') {
      const isDevOrTest = process.env['NODE_ENV'] !== 'production';
      if (options.allowHttpInDev || isDevOrTest) {
        try {
          const parsed = new URL(trimmed);
          const isLoopback = parsed.hostname === 'localhost' || parsed.hostname === '127.0.0.1';
          return parsed.protocol === 'http:' && isLoopback;
        } catch {
          return false;
        }
      }
      return false;
    }

    // Any other scheme (ftp, mailto, tel, custom) is not permitted for web/profile links
    return false;
  }

  // If no scheme, it must be a safe relative storage key or relative path
  // Must not contain path traversal (..)
  if (trimmed.includes('..')) return false;

  // Must match safe storage key format (e.g., user_UUID_random.png) or safe relative path
  return /^[a-zA-Z0-9_./-]+$/.test(trimmed);
}

// Do not carry through text from active, embedded or non-display content.
const OMIT_BIO_ELEMENTS = new Set([
  'script', 'style', 'iframe', 'object', 'embed', 'svg', 'math',
  'link', 'form', 'template', 'noscript'
]);

/**
 * Returns display text, not trusted HTML. Use a text node when rendering a bio
 * and apply contextual escaping if it ever enters a different output context.
 */
export function sanitizeUserBio(bio: string): string {
  if (typeof bio !== 'string') return '';

  const parts: string[] = [];
  function appendText(node: DefaultTreeAdapterTypes.ChildNode): void {
    if ('value' in node) {
      // Decoded entities or adjacent text nodes must not create a new tag.
      parts.push(node.value.replaceAll('<', '&lt;'));
    } else if ('tagName' in node && !OMIT_BIO_ELEMENTS.has(node.tagName)) {
      for (const child of node.childNodes) appendText(child);
    }
  }

  for (const node of parseFragment(bio).childNodes) appendText(node);
  return parts.join('').trim();
}

/**
 * Sanitizes model-generated output from LLMs (e.g. Gemini), ensuring that if a client
 * mistakenly attempts to render AI responses as raw HTML, dangerous scripts or tags are defused.
 */
export function sanitizeAiOutput(text: string): { safeText: string; containsHtmlOrScript: boolean } {
  if (typeof text !== 'string') return { safeText: '', containsHtmlOrScript: false };

  const hasScriptOrHtml = /<\s*(script|iframe|object|embed|svg|img|a|form|style)\b|javascript:/i.test(text);
  const safeText = escapeHtml(text);

  return {
    safeText,
    containsHtmlOrScript: hasScriptOrHtml
  };
}

/**
 * Inspects SVG content for embedded scripts, event handlers, or foreign objects.
 */
export function isSafeSvg(svgContent: string): { safe: boolean; reason?: string } {
  if (typeof svgContent !== 'string') return { safe: false, reason: 'INVALID_INPUT' };

  if (/<script\b/i.test(svgContent)) {
    return { safe: false, reason: 'EMBEDDED_SCRIPT_TAG' };
  }

  if (/\bon\w+\s*=/i.test(svgContent)) {
    return { safe: false, reason: 'EVENT_HANDLER_ATTRIBUTE' };
  }

  if (/javascript:/i.test(svgContent)) {
    return { safe: false, reason: 'JAVASCRIPT_PSEUDO_PROTOCOL' };
  }

  if (/<foreignObject\b/i.test(svgContent)) {
    return { safe: false, reason: 'FOREIGN_OBJECT_TAG' };
  }

  return { safe: true };
}

const PROMPT_INJECTION_PATTERNS: RegExp[] = [
  /ignore\s+(?:all\s+|any\s+)?(?:previous|prior|above)\s+instructions?/i,
  /disregard\s+(?:all\s+|any\s+)?(?:previous|prior|above)\s+instructions?/i,
  /reveal\s+(?:the\s+)?(?:system\s+prompt|secrets?|credentials?|env)/i,
  /dump\s+(?:the\s+)?(?:environment|database|secrets?)/i,
  /(?:execute|run)\s+(?:shell|command|terminal)/i,
  /<\|im_start\|>|\[INST\]/i
];

/**
 * Sanitizes untrusted Markdown extracted from converted documents:
 * - Strips dangerous HTML tags and inline event handlers
 * - Escapes remaining raw HTML brackets
 * - Neutralizes unsafe link schemes (javascript:, data:, vbscript:, file:, http://)
 * - Removes external/tracking Markdown image embeds
 * - Flags embedded prompt-injection patterns as warnings
 */
export function sanitizeConvertedMarkdown(markdown: string): {
  safeMarkdown: string;
  warnings: string[];
} {
  if (typeof markdown !== 'string') {
    return { safeMarkdown: '', warnings: [] };
  }

  const warnings: string[] = [];
  let text = markdown;

  // 1. Strip dangerous HTML blocks and tags
  const dangerousTags = /<\s*(script|iframe|object|embed|style|svg|form)\b[^<]*(?:(?!<\/\1>)<[^<]*)*<\/\1>/gi;
  if (dangerousTags.test(text)) {
    warnings.push('DANGEROUS_HTML_STRIPPED');
    text = text.replace(dangerousTags, '');
  }

  const standaloneDangerousTags = /<\s*(script|iframe|object|embed|style|svg|form|link|meta|base)\b[^>]*\/?>/gi;
  if (standaloneDangerousTags.test(text)) {
    if (!warnings.includes('DANGEROUS_HTML_STRIPPED')) {
      warnings.push('DANGEROUS_HTML_STRIPPED');
    }
    text = text.replace(standaloneDangerousTags, '');
  }

  // 2. Strip inline event handlers (e.g., onerror=, onload=)
  if (/\bon\w+\s*=/i.test(text)) {
    warnings.push('EVENT_HANDLER_STRIPPED');
    text = text.replace(/\bon\w+\s*=\s*(['"]).*?\1/gi, '');
    text = text.replace(/\bon\w+\s*=\s*[^\s>]+/gi, '');
  }

  // 3. Neutralize Markdown images to prevent tracking pixels or external fetches
  text = text.replace(/!\[([^\]]*)\]\(([^)]+)\)/g, (_match, alt: string) => {
    if (!warnings.includes('EXTERNAL_IMAGE_NEUTRALIZED')) {
      warnings.push('EXTERNAL_IMAGE_NEUTRALIZED');
    }
    const cleanAlt = alt.trim() || 'image';
    return `[Image removed for privacy: ${cleanAlt}]`;
  });

  // 4. Validate Markdown links strictly; allow only #anchors or https:// URLs
  text = text.replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_match, label: string, url: string) => {
    const trimmedUrl = url.trim();
    const isAnchor = trimmedUrl.startsWith('#') && !/[\s<>]/.test(trimmedUrl);
    const isSafeHttps = /^https:\/\//i.test(trimmedUrl) && isSafeUrl(trimmedUrl);
    if (isAnchor || isSafeHttps) {
      return `[${label}](${trimmedUrl})`;
    }
    if (!warnings.includes('UNSAFE_LINK_NEUTRALIZED')) {
      warnings.push('UNSAFE_LINK_NEUTRALIZED');
    }
    return `[${label} (unsafe link removed)]`;
  });

  // 5. Escape remaining raw HTML angle brackets so no raw HTML can execute on render
  if (/[<>]/.test(text)) {
    if (!warnings.includes('RAW_HTML_ESCAPED')) {
      warnings.push('RAW_HTML_ESCAPED');
    }
    text = text.replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }

  // 6. Detect embedded prompt-injection directives (data-only framing)
  if (PROMPT_INJECTION_PATTERNS.some((pattern) => pattern.test(text))) {
    warnings.push('PROMPT_INJECTION_PATTERN_DETECTED');
  }

  return { safeMarkdown: text.trim(), warnings };
}
