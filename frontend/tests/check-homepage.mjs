// Exercise the actual static output before deployment, without JavaScript or a settings API.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const html = readFileSync(new URL('../build/index.html', import.meta.url), 'utf8');
const main = html.match(/<main\b[^>]*>([\s\S]*?)<\/main>/)?.[1] ?? '';
assert.match(main, /<h1\b[^>]*>Hear your notes/, 'Homepage heading missing from index.html');
assert.match(main, /<button\b[^>]*>[\s\S]*?Play demo[\s\S]*?<\/button>/, 'Piano demo is missing');
assert.match(main, /Announcement/, 'Homepage announcement is missing');
assert.match(main, /Namaste, welcome to Swara Studio/, 'Homepage greeting is missing');
assert.match(main, /id="demos-heading"/, 'Demo section heading is missing');
assert.match(main, /id="pages-heading"/, 'Page links section heading is missing');
assert.match(html, />Skip to header</, 'Skip to header link is missing');
assert.match(html, />Skip to main content</, 'Skip to main content link is missing');
assert.match(html, />Sign In</, 'Sign In link must stay outside the menu');
assert.match(html, />Create Account</, 'Create Account link must stay outside the menu');
for (const route of ['studio', 'tools', 'tools/lyrics', 'tools/tuner', 'tools/beats', 'tools/midi-extractor', 'downloads', 'settings', 'profile', 'login', 'blog', 'help', 'onboarding', 'accessibility', 'contact', 'privacy', 'terms']) {
	assert.ok(new RegExp(`href="(?:\\./|/)${route}/`).test(main), 'Missing homepage link to ' + route);
}
assert.doesNotMatch(main, /Checking availability|Checking session|Sign in required/);
assert.equal(html.match(/<title>/g)?.length, 1, 'Expected one page title');
const footer = html.match(/<footer\b[^>]*>([\s\S]*?)<\/footer>/)?.[1] ?? '';
assert.match(footer, /© 2026 Swara Studio\. All rights reserved\./);
assert.match(main, /<p[^>]*role="status"[^>]*>/);
assert.doesNotMatch(main, /role="status"[^>]*sr-only/);
assert.match(footer, /<nav\b[^>]*aria-label="Footer"/);
const links = Array.from(footer.matchAll(/href="([^"]+)"/g), match => match[1]);
for (const route of ['blog', 'onboarding', 'help', 'contact', 'accessibility', 'privacy', 'terms']) {
	assert.ok(links.some(href => href.endsWith('/' + route + '/')), 'Missing footer link to ' + route);
	assert.ok(readFileSync(new URL('../build/' + route + '/index.html', import.meta.url)).length);
}
console.log('Verified prerendered homepage, demo, page links and footer destinations.');

// A server runtime in the client bundle makes setContext throw on first load.
const chunks = readdirSync(new URL('../build/_app/immutable/chunks/', import.meta.url));
assert.ok(!chunks.some(name => name.startsWith('index-server.') || name.startsWith('browser-fallback.')),
	'Browser build contains server-side Svelte or environment exports');
console.log('Verified client runtime selection.');
