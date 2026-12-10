import { useState, type ReactNode } from "react";
import { api, errorText } from "./api";

/** Link mở bài đã đăng trong trình duyệt mặc định (webview không tự mở link target=_blank). */
export function PostLink({ url, className, children }: { url: string; className?: string; children: ReactNode }) {
  const [err, setErr] = useState<string | null>(null);
  return (
    <>
      <a
        className={className}
        href={url}
        onClick={(e) => {
          e.preventDefault();
          setErr(null);
          api.openPostUrl(url).catch((x: unknown) => setErr(errorText(x)));
        }}
      >
        {children}
      </a>
      {err && <span className="ml-1 text-xs text-bad">{err}</span>}
    </>
  );
}
