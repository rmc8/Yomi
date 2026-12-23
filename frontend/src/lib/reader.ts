import DOMPurify from "dompurify";
import { linkPreview } from "#lib/api";
import { highlightPlain, renderMarkdown, withHeadingIds, type TocEntry } from "#lib/markdown";
import type { DocumentRecord } from "#lib/types";

export function formatDate(iso: string, locale: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(locale, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit"
  });
}

export function parseTags(json: string | null): string[] {
  if (!json) return [];
  try {
    const parsed = JSON.parse(json);
    return Array.isArray(parsed) ? parsed.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export function estimateMinutes(contentLength: number): number {
  if (!contentLength) return 1;
  return Math.max(1, Math.round(contentLength / 400));
}

export function resolveUrl(raw: string, base: string | null): string {
  if (!base || !raw) return raw;
  if (/^(https?:|mailto:|#|data:)/i.test(raw)) return raw;
  try {
    return new URL(raw, base).toString();
  } catch {
    return raw;
  }
}

export function hasMarkdownBody(doc: DocumentRecord): boolean {
  if (!doc.text_content) return false;
  if (!doc.extracted_html) return true;
  if (
    doc.content_type &&
    doc.content_type !== "at.markpub.markdown" &&
    doc.content_type !== "site.standard.document"
  ) {
    return false;
  }
  return /(^|\n)(#{1,6}\s|```)/.test(doc.text_content);
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

export function createReaderRenderer() {
  const renderedCache = new Map<string, string>();
  const tocCache = new Map<string, TocEntry[]>();

  function renderBody(doc: DocumentRecord): string {
    const useMarkdown = hasMarkdownBody(doc);
    const cacheKey = `${doc.uri}|${doc.synced_at}|${useMarkdown ? "md" : doc.extracted_html ? "html" : "empty"}`;
    const cached = renderedCache.get(cacheKey);
    if (cached !== undefined) return cached;

    let rawHtml = "";
    if (useMarkdown && doc.text_content) {
      const normalized = doc.text_content.replace(
        /^```([a-zA-Z0-9_-]+):([^\n]+)$/gm,
        (_, lang: string, title: string) =>
          `<div class="code-title">${title.trim()}</div>\n\`\`\`${lang}`
      );
      rawHtml = renderMarkdown(normalized);
    } else if (doc.extracted_html) {
      rawHtml = doc.extracted_html;
    }

    const sanitized = DOMPurify.sanitize(rawHtml, {
      ADD_ATTR: ["target", "rel", "loading"]
    });

    let finalHtml = sanitized;
    if (typeof DOMParser !== "undefined") {
      const parsed = new DOMParser().parseFromString(sanitized, "text/html");
      const base = doc.canonical_url ?? (doc.source_domain ? `https://${doc.source_domain}` : null);
      if (!useMarkdown) {
        for (const pre of parsed.querySelectorAll("pre")) {
          const code = pre.querySelector("code");
          if (!code || code.classList.contains("hljs")) continue;
          const cls = code.getAttribute("class") ?? "";
          const match = cls.match(/language-([\w-]+)/);
          const lang = match ? match[1] : "";
          code.textContent = code.textContent ?? "";
          code.setAttribute("class", `hljs${lang ? ` language-${lang}` : ""}`);
          code.setAttribute("data-lang", lang);
        }
      }
      for (const img of parsed.querySelectorAll("img")) {
        const src = img.getAttribute("src");
        if (src) img.setAttribute("src", resolveUrl(src, base));
        img.setAttribute("loading", "lazy");
      }
      for (const a of parsed.querySelectorAll("a")) {
        const href = a.getAttribute("href");
        if (href) {
          const abs = resolveUrl(href, base);
          a.setAttribute("href", abs);
          if (/^https?:/i.test(abs)) {
            a.setAttribute("target", "_blank");
            a.setAttribute("rel", "noopener noreferrer");
          }
        }
      }
      for (const code of parsed.querySelectorAll("pre > code.language-atomic-answer")) {
        const pre = code.parentElement;
        if (!pre) continue;
        const raw = code.textContent ?? "";
        const [head, points = ""] = raw.split(/\n---\n/);
        const lines = head.split("\n");
        const question = lines
          .find((line) => /^Q[:：]/.test(line))
          ?.replace(/^Q[:：]\s*/, "")
          .trim();
        const answerStart = lines.findIndex((line) => /^A[:：]/.test(line));
        const answer =
          answerStart >= 0
            ? [
                lines[answerStart].replace(/^A[:：]\s*/, ""),
                ...lines.slice(answerStart + 1)
              ]
                .join(" ")
                .trim()
            : "";
        const bullets = points
          .split("\n")
          .map((line) => line.trim())
          .filter((line) => /^[-*]\s+/.test(line))
          .map((line) => line.replace(/^[-*]\s+/, ""));

        const card = parsed.createElement("div");
        card.className = "yomi-summary";
        if (question) {
          const q = parsed.createElement("p");
          q.className = "yomi-summary-q";
          q.textContent = question;
          card.append(q);
        }
        if (answer) {
          const a2 = parsed.createElement("p");
          a2.className = "yomi-summary-a";
          a2.textContent = answer;
          card.append(a2);
        }
        if (bullets.length > 0) {
          const ul = parsed.createElement("ul");
          for (const bullet of bullets) {
            const li = parsed.createElement("li");
            li.textContent = bullet;
            ul.append(li);
          }
          card.append(ul);
        }
        pre.replaceWith(card);
      }
      finalHtml = parsed.body.innerHTML;
    }
    if (typeof DOMParser !== "undefined") {
      const ogDoc = new DOMParser().parseFromString(finalHtml, "text/html");
      for (const p of ogDoc.querySelectorAll("p")) {
        const links = p.querySelectorAll("a");
        if (links.length !== 1) continue;
        const a = links[0];
        const href = a.getAttribute("href") ?? "";
        if (!/^https?:\/\//i.test(href)) continue;
        const text = (p.textContent ?? "").trim();
        if (text !== href && text !== a.textContent?.trim()) continue;
        if (p.children.length !== 1) continue;
        const card = ogDoc.createElement("div");
        card.className = "yomi-og-card";
        card.setAttribute("data-url", href);
        card.innerHTML =
          `<a href="${href.replace(/"/g, "&quot;")}" target="_blank" rel="noopener noreferrer">` +
          `<span class="yomi-og-title">${escapeHtml(href)}</span>` +
          `<span class="yomi-og-url">${escapeHtml(href)}</span>` +
          `</a>`;
        p.replaceWith(card);
      }
      finalHtml = ogDoc.body.innerHTML;
    }
    if (typeof DOMParser !== "undefined") {
      const hlDoc = new DOMParser().parseFromString(finalHtml, "text/html");
      let changed = false;
      for (const code of hlDoc.querySelectorAll("pre > code.hljs[data-lang]")) {
        const lang = code.getAttribute("data-lang") ?? "";
        const text = code.textContent ?? "";
        if (code.querySelector("span.hljs-keyword,span.hljs-string,span.hljs-number,span.hljs-title")) {
          continue;
        }
        code.innerHTML = highlightPlain(text, lang);
        code.removeAttribute("data-lang");
        changed = true;
      }
      if (changed) finalHtml = hlDoc.body.innerHTML;
    }
    const withIds = withHeadingIds(finalHtml);
    finalHtml = withIds.html;
    tocCache.set(doc.uri, withIds.toc);

    renderedCache.set(cacheKey, finalHtml);
    return finalHtml;
  }

  function tocFor(uri: string | null | undefined): TocEntry[] {
    if (!uri) return [];
    return tocCache.get(uri) ?? [];
  }

  return { renderBody, tocFor };
}

export function clearReaderFind(readerPane: HTMLElement | undefined): void {
  if (!readerPane) return;
  const marks = readerPane.querySelectorAll("mark.yomi-find");
  for (const mark of marks) {
    const parent = mark.parentNode;
    if (!parent) continue;
    parent.replaceChild(document.createTextNode(mark.textContent ?? ""), mark);
    parent.normalize();
  }
}

export function focusFindMark(readerPane: HTMLElement | undefined, index: number): void {
  if (!readerPane) return;
  const marks = readerPane.querySelectorAll<HTMLElement>("mark.yomi-find");
  marks.forEach((m) => m.classList.remove("yomi-find-active"));
  const target = marks[index];
  if (!target) return;
  target.classList.add("yomi-find-active");
  target.scrollIntoView({ block: "center", behavior: "smooth" });
}

export function applyReaderFind(
  readerPane: HTMLElement | undefined,
  query: string
): { count: number; index: number } {
  if (!readerPane) return { count: 0, index: 0 };
  clearReaderFind(readerPane);
  const trimmed = query.trim();
  if (!trimmed) return { count: 0, index: 0 };
  const root = readerPane.querySelector(".prose-yomi");
  if (!root) return { count: 0, index: 0 };
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  const lower = trimmed.toLowerCase();
  let total = 0;
  for (const node of nodes) {
    if (!node.nodeValue) continue;
    const text = node.nodeValue;
    const lowered = text.toLowerCase();
    if (!lowered.includes(lower)) continue;
    const frag = document.createDocumentFragment();
    let cursor = 0;
    let found = lowered.indexOf(lower, cursor);
    while (found !== -1) {
      if (found > cursor) frag.appendChild(document.createTextNode(text.slice(cursor, found)));
      const mark = document.createElement("mark");
      mark.className = "yomi-find";
      mark.textContent = text.slice(found, found + trimmed.length);
      frag.appendChild(mark);
      total++;
      cursor = found + trimmed.length;
      found = lowered.indexOf(lower, cursor);
    }
    if (cursor < text.length) frag.appendChild(document.createTextNode(text.slice(cursor)));
    node.parentNode?.replaceChild(frag, node);
  }
  if (total > 0) focusFindMark(readerPane, 0);
  return { count: total, index: 0 };
}

export function stepReaderFind(
  readerPane: HTMLElement | undefined,
  count: number,
  index: number,
  delta: number
): number {
  if (count === 0) return 0;
  const next = (index + delta + count) % count;
  focusFindMark(readerPane, next);
  return next;
}

export async function hydrateReaderImages(
  readerPane: HTMLElement | undefined,
  cachedImageUrl: (url: string) => Promise<string>
): Promise<void> {
  if (!readerPane) return;
  const imgs = readerPane.querySelectorAll<HTMLImageElement>(".prose-yomi img");
  for (const img of imgs) {
    const remote = img.dataset.remoteSrc ?? img.getAttribute("src");
    if (!remote || !/^https?:/i.test(remote)) continue;
    img.dataset.remoteSrc = remote;
    void cachedImageUrl(remote).then((src) => {
      if (img.dataset.remoteSrc === remote) img.src = src;
    });
  }
  const cards = readerPane.querySelectorAll<HTMLElement>(".yomi-og-card[data-url]");
  for (const card of cards) {
    if (card.dataset.ogLoaded === "1") continue;
    const url = card.dataset.url;
    if (!url) continue;
    card.dataset.ogLoaded = "1";
    void linkPreview(url)
      .then((preview) => {
        const title = preview.title?.trim();
        if (!title) return;
        const a = card.querySelector("a");
        if (!a) return;
        const titleEl = card.querySelector<HTMLElement>(".yomi-og-title");
        if (titleEl) titleEl.textContent = title;
        const urlEl = card.querySelector<HTMLElement>(".yomi-og-url");
        if (urlEl) urlEl.textContent = preview.site_name ?? new URL(url).hostname;
        if (preview.description) {
          const desc = document.createElement("span");
          desc.className = "yomi-og-desc";
          desc.textContent = preview.description;
          a.append(desc);
        }
        if (preview.image) {
          const img = document.createElement("img");
          img.className = "yomi-og-image";
          img.setAttribute("loading", "lazy");
          img.src = preview.image;
          a.prepend(img);
        }
        card.classList.add("yomi-og-loaded");
      })
      .catch(() => {});
  }
}
