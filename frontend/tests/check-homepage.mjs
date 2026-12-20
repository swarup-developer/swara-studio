// Exercise the actual static output before deployment, without JavaScript or a settings API.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const html = readFileSync(new URL('../build/index.html', import.meta.url), 'utf8');
const main = html.match(/<main\b[^>]*>([\s\S]*?)<\/main>/)?.[1] ?? '';
assert.match(main, /<h1\b[^>]*>Hear your notes/, 'Homepage heading missing from index.html');
assert.match(main, /<button\b[^>]*>[\s\S]*?Play demo[\s\S]*?<\/button>/, 'Piano demo is missing');
assert.doesNotMatch(main, /Checking availability|Checking session|Sign in required/);
assert.equal(html.match(/<title>/g)?.length, 1, 'Expected one page title');
console.log('Verified prerendered homepage and demo.');

// A server runtime in the client bundle makes setContext throw on first load.
const chunks = readdirSync(new URL('../build/_app/immutable/chunks/', import.meta.url));
assert.ok(!chunks.some(name => name.startsWith('index-server.') || name.startsWith('browser-fallback.')),
	'Browser build contains server-side Svelte or environment exports');
console.log('Verified client runtime selection.');
