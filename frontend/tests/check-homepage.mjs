// Exercise the actual static output before deployment, without JavaScript or a settings API.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const html = readFileSync(new URL('../build/index.html', import.meta.url), 'utf8');
const header = html.match(/<header\b[^>]*>([\s\S]*?)<\/header>/)?.[1] ?? '';
const main = html.match(/<main\b[^>]*>([\s\S]*?)<\/main>/)?.[1] ?? '';
const footer = html.match(/<footer\b[^>]*>([\s\S]*?)<\/footer>/)?.[1] ?? '';

assert.match(main, /<h1\b[^>]*>Hear your notes/, 'Homepage heading missing from index.html');
assert.match(main, /<button\b[^>]*>[\s\S]*?Play demo[\s\S]*?<\/button>/, 'Piano demo is missing');
assert.match(main, /id="preview-heading"/, 'Live Studio preview heading is missing');
assert.match(main, /studio-preview\.jpg/, 'Live Studio preview image is missing');
assert.match(header, /logo-192\.png/, 'Swara Studio logo is missing from header');
assert.match(main, /id="features-heading"/, 'Features section heading is missing');
assert.match(main, /id="instruments-heading"/, 'Instruments section heading is missing');
assert.match(main, /id="notation-heading"/, 'Notation examples section heading is missing');
assert.match(main, /id="how-heading"/, 'How it works section heading is missing');
assert.match(main, /id="faq-heading"/, 'FAQ section heading is missing');
assert.match(main, /id="start-heading"/, 'Bottom CTA section heading is missing');
assert.match(html, />Skip to header</, 'Skip to header link is missing');
assert.match(html, />Skip to main content</, 'Skip to main content link is missing');

// Keep header and footer clean of Create Account / Sign In links.
assert.doesNotMatch(header, /Create Account|Sign In/i, 'Header should not show Sign In / Create Account links');
assert.doesNotMatch(footer, /Create Account|Sign In/i, 'Footer should not show Sign In / Create Account links');

assert.doesNotMatch(main, /Checking availability|Checking session|Sign in required/);
assert.equal(html.match(/<title>/g)?.length, 1, 'Expected one page title');
assert.match(footer, /© 2026 Swara Studio\. All rights reserved\./);
assert.match(main, /<p[^>]*role="status"[^>]*>/);
assert.doesNotMatch(main, /role="status"[^>]*sr-only/);
assert.match(footer, /<nav\b[^>]*aria-label="Footer"/);

const links = Array.from(footer.matchAll(/href="([^"]+)"/g), match => match[1]);
for (const route of ['blog', 'onboarding', 'help', 'contact', 'accessibility', 'privacy', 'terms']) {
	assert.ok(links.some(href => href.endsWith('/' + route + '/')), 'Missing footer link to ' + route);
	assert.ok(readFileSync(new URL('../build/' + route + '/index.html', import.meta.url)).length);
}
console.log('Verified prerendered homepage, clean header/footer, demo, and footer destinations.');

// A server runtime in the client bundle makes setContext throw on first load.
const chunks = readdirSync(new URL('../build/_app/immutable/chunks/', import.meta.url));
assert.ok(!chunks.some(name => name.startsWith('index-server.') || name.startsWith('browser-fallback.')),
	'Browser build contains server-side Svelte or environment exports');
console.log('Verified client runtime selection.');
