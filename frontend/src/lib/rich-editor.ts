import type { Editor } from "@tiptap/core";
import Heading1Icon from "@lucide/svelte/icons/heading-1";
import Heading2Icon from "@lucide/svelte/icons/heading-2";
import Heading3Icon from "@lucide/svelte/icons/heading-3";
import ImageIcon from "@lucide/svelte/icons/image";
import LinkIcon from "@lucide/svelte/icons/link";
import ListIcon from "@lucide/svelte/icons/list";
import ListOrderedIcon from "@lucide/svelte/icons/list-ordered";
import QuoteIcon from "@lucide/svelte/icons/quote";
import CodeIcon from "@lucide/svelte/icons/code";
import MinusIcon from "@lucide/svelte/icons/minus";
import TextIcon from "@lucide/svelte/icons/type";
import TableIcon from "@lucide/svelte/icons/table";
import ListChecksIcon from "@lucide/svelte/icons/list-checks";
import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
import { i18n } from "#lib/i18n.svelte";

export type UrlPromptKind = "image" | "link" | "card";

export interface SlashItem {
  id: string;
  keywords: string[];
  icon: typeof TextIcon;
  action: (editor: Editor) => void;
}

export const CODE_LANGUAGES = [
  "", "bash", "c", "cpp", "csharp", "css", "diff", "dockerfile", "go", "graphql",
  "html", "java", "javascript", "json", "kotlin", "markdown", "nginx", "php",
  "plaintext", "python", "ruby", "rust", "scss", "shell", "sql", "svelte",
  "swift", "toml", "typescript", "xml", "yaml"
];

export function createSlashItems(openUrlPrompt: (kind: UrlPromptKind) => void): SlashItem[] {
  return [
    {
      id: "paragraph",
      keywords: ["p", "text", "paragraph", "テキスト"],
      icon: TextIcon,
      action: (ed) => ed.chain().focus().setParagraph().run()
    },
    {
      id: "h1",
      keywords: ["h1", "heading", "title", "見出し"],
      icon: Heading1Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 1 }).run()
    },
    {
      id: "h2",
      keywords: ["h2", "heading", "見出し"],
      icon: Heading2Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 2 }).run()
    },
    {
      id: "h3",
      keywords: ["h3", "heading", "見出し"],
      icon: Heading3Icon,
      action: (ed) => ed.chain().focus().toggleHeading({ level: 3 }).run()
    },
    {
      id: "bulletList",
      keywords: ["ul", "list", "bullet", "リスト", "箇条書き"],
      icon: ListIcon,
      action: (ed) => ed.chain().focus().toggleBulletList().run()
    },
    {
      id: "orderedList",
      keywords: ["ol", "list", "number", "番号"],
      icon: ListOrderedIcon,
      action: (ed) => ed.chain().focus().toggleOrderedList().run()
    },
    {
      id: "blockquote",
      keywords: ["quote", "blockquote", "引用"],
      icon: QuoteIcon,
      action: (ed) => ed.chain().focus().toggleBlockquote().run()
    },
    {
      id: "codeBlock",
      keywords: ["code", "pre", "コード"],
      icon: CodeIcon,
      action: (ed) => ed.chain().focus().toggleCodeBlock().run()
    },
    {
      id: "image",
      keywords: ["image", "img", "photo", "画像"],
      icon: ImageIcon,
      action: () => openUrlPrompt("image")
    },
    {
      id: "link",
      keywords: ["link", "url", "card", "リンク"],
      icon: LinkIcon,
      action: () => openUrlPrompt("link")
    },
    {
      id: "taskList",
      keywords: ["task", "todo", "checkbox", "チェック", "タスク"],
      icon: ListChecksIcon,
      action: (ed) => ed.chain().focus().toggleTaskList().run()
    },
    {
      id: "table",
      keywords: ["table", "grid", "表"],
      icon: TableIcon,
      action: (ed) =>
        ed.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()
    },
    {
      id: "linkCard",
      keywords: ["card", "ogp", "preview", "リンクカード"],
      icon: ExternalLinkIcon,
      action: () => openUrlPrompt("card")
    },
    {
      id: "divider",
      keywords: ["hr", "divider", "line", "区切り"],
      icon: MinusIcon,
      action: (ed) => ed.chain().focus().setHorizontalRule().run()
    }
  ];
}

export function filterSlashItems(items: SlashItem[], query: string): SlashItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return items;
  return items.filter((item) => {
    const label = i18n.t(`block.${item.id}.label`).toLowerCase();
    const description = i18n.t(`block.${item.id}.description`).toLowerCase();
    return (
      label.includes(q) ||
      description.includes(q) ||
      item.keywords.some((keyword) => keyword.toLowerCase().includes(q))
    );
  });
}

export function getEditorMarkdown(instance: Editor): string {
  const storage = instance.storage as unknown as {
    markdown?: { getMarkdown?: () => string };
  };
  return storage.markdown?.getMarkdown?.() ?? "";
}

export function normalizeUrl(raw: string, allowMailto: boolean): string | null {
  const value = raw.trim();
  if (!value) return null;
  if (/^https?:\/\//i.test(value)) return value;
  if (allowMailto && /^mailto:/i.test(value)) return value;
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(value)) return null;
  return `https://${value}`;
}

export function insertUrlPromptContent(editor: Editor, kind: UrlPromptKind, url: string) {
  if (kind === "image") {
    editor.chain().focus().setImage({ src: url }).run();
  } else if (kind === "card") {
    const html = `<div class="yomi-og-card" data-url="${url.replace(/"/g, "&quot;")}"><a href="${url.replace(/"/g, "&quot;")}" target="_blank" rel="noopener">${url}</a></div>`;
    editor.chain().focus().insertContent(html).run();
  } else {
    editor
      .chain()
      .focus()
      .insertContent({
        type: "text",
        text: url,
        marks: [{ type: "link", attrs: { href: url } }]
      })
      .run();
  }
}
