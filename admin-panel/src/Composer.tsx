import { useState, useRef } from "react";
import { Bold, Italic, Heading2, Code, Quote, Eye, Pencil } from "./Icon";
import { api, describe } from "./api";

export type Draft = { title: string; content: string };

export function Composer({
  draft,
  change,
  disabled,
}: {
  draft: Draft;
  change: (value: Draft) => void;
  disabled: boolean;
}) {
  const [preview, setPreview] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const [loading, setLoading] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);
  function insert(left: string, right: string) {
    const el = area.current;
    if (!el) return;
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const selection = draft.content.slice(start, end) || "文字";
    change({
      ...draft,
      content:
        draft.content.slice(0, start) +
        left +
        selection +
        right +
        draft.content.slice(end),
    });
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(
        start + left.length,
        start + left.length + selection.length,
      );
    });
  }
  async function toggle() {
    if (preview !== null) {
      setPreview(null);
      return;
    }
    setMessage("");
    setLoading(true);
    try {
      setPreview(await api<string>("preview", { content: draft.content }));
    } catch (e) {
      setMessage(describe(e));
    } finally {
      setLoading(false);
    }
  }
  return (
    <div className="composer">
      <div className="toolbar">
        {(
          [
            ["二级标题", Heading2, "## ", ""],
            ["加粗", Bold, "**", "**"],
            ["斜体", Italic, "*", "*"],
            ["引用", Quote, "> ", ""],
            ["行内代码", Code, "`", "`"],
          ] as const
        ).map(([name, Icon, l, r]) => (
          <button
            className="icon"
            title={name}
            aria-label={name}
            key={name}
            disabled={preview !== null || disabled || loading}
            onClick={() => insert(l, r)}
          >
            <Icon size={17} />
          </button>
        ))}
        <button className="plain right" disabled={loading} onClick={toggle}>
          {preview === null ? (
            <>
              <Eye />
              预览
            </>
          ) : (
            <>
              <Pencil />
              编辑
            </>
          )}
        </button>
      </div>
      {message && <p role="alert">{message}</p>}
      {preview === null ? (
        <fieldset disabled={disabled || loading}>
          <input
            aria-label="文章标题"
            className="headline"
            placeholder="输入文章标题"
            value={draft.title}
            maxLength={160}
            onChange={(e) => change({ ...draft, title: e.target.value })}
          />
          <textarea
            aria-label="文章正文"
            placeholder="写下你的想法，支持 Markdown…"
            ref={area}
            value={draft.content}
            onChange={(e) => change({ ...draft, content: e.target.value })}
          />
        </fieldset>
      ) : (
        <div className="reading">
          <h1>{draft.title}</h1>
          <div dangerouslySetInnerHTML={{ __html: preview }} />
        </div>
      )}
      <div className="stats">
        Markdown　·　{Array.from(draft.content).length} 字符
      </div>
    </div>
  );
}
