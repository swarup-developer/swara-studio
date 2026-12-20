const escapeHtml = (raw: string) => raw.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
/** Render a small inline markdown subset without interpreting generated HTML a second time. */
export function safeInline(raw: string, base: string, kind: 'blog' | 'help'): string {
	const tokens = /\[([^\]]+)\]\(([^)]+)\)|`([^`]+)`|\*\*([^*]+)\*\*|\*([^*]+)\*/g;
	let result = '', offset = 0;
	for (const m of raw.matchAll(tokens)) {
		result += escapeHtml(raw.slice(offset, m.index));
		if (m[1] !== undefined) {
			const target = m[2].trim();
			const valid = !/[\u0000-\u0020\u007f\\]/.test(target);
			let href = '';
			if (valid && /^https?:\/\//i.test(target)) href = target;
			else if (valid && target.startsWith('/') && !target.startsWith('//') && !target.includes('\\')) href = target;
			else if (valid && target.startsWith('../') && !target.includes('\\')) href = base + '/' + target.slice(3);
			else if (/^[\w-]+$/.test(target)) href = base + (kind === 'blog' ? '/blog/post/?slug=' : '/help/article/?slug=') + encodeURIComponent(target);
			result += href ? '<a href="' + escapeHtml(href) + '">' + escapeHtml(m[1]) + '</a>' : escapeHtml(m[1]);
		} else if (m[3] !== undefined) result += '<code>' + escapeHtml(m[3]) + '</code>';
		else if (m[4] !== undefined) result += '<strong>' + escapeHtml(m[4]) + '</strong>';
		else result += '<em>' + escapeHtml(m[5]) + '</em>';
		offset = (m.index ?? 0) + m[0].length;
	}
	return result + escapeHtml(raw.slice(offset));
}
