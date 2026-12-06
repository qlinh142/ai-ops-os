import { useState } from "react";

import { adapt, MAX, NAME, PLATFORMS, SAMPLE_CAPTIONS, type Platform } from "./data";
import { useProto } from "./store";

const VIDEOS = Object.keys(SAMPLE_CAPTIONS);

/** Bản mẫu màn Soạn bài (D3): caption chung từ Excel, xem trước từng nền tảng, đăng ngay hoặc đặt lịch. */
export function ComposeProto({ onDone }: { onDone: () => void }) {
  const { addTargets, accounts } = useProto();
  const [video, setVideo] = useState(VIDEOS[0] ?? "");
  const [caption, setCaption] = useState(SAMPLE_CAPTIONS[VIDEOS[0] ?? ""] ?? "");
  const [picked, setPicked] = useState<Platform[]>(["facebook", "instagram", "threads", "youtube"]);
  const [tab, setTab] = useState<Platform>("facebook");
  const [when, setWhen] = useState<"now" | "later">("later");
  const [at, setAt] = useState("2026-12-07T19:00");
  const [privacy, setPrivacy] = useState("private");
  const [aiBusy, setAiBusy] = useState(false);

  const a = adapt(caption);
  const connected = (p: Platform) => accounts.find((x) => x.platform === p)?.name != null;
  const blocked = (p: Platform) => !connected(p) || (p === "threads" && a.threadsTooLong);

  function chooseVideo(v: string) {
    setVideo(v);
    setCaption(SAMPLE_CAPTIONS[v] ?? "");
  }

  function aiSuggest() {
    setAiBusy(true);
    setTimeout(() => {
      setCaption((c) => c + (c.includes("Lưu lại") ? "" : "\nLưu lại để mua sắm Noel nhé 💄"));
      setAiBusy(false);
    }, 700);
  }

  const toPost = picked.filter((p) => !blocked(p));

  return (
    <section>
      <h1 className="text-2xl font-bold">Soạn bài</h1>
      <p className="mt-1 text-sm text-mute">Chế độ Thủ công: tự chọn video, sửa caption, tự bấm đăng.</p>
      <div className="mt-5 grid gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <div className="rounded-card border border-line bg-surface p-5">
          <label className="block text-sm font-semibold" htmlFor="video">Video</label>
          <select id="video" className="mt-1 min-h-11 w-full rounded-lg border border-line bg-surface px-3" value={video} onChange={(e) => chooseVideo(e.target.value)}>
            {VIDEOS.map((v) => <option key={v}>{v}</option>)}
          </select>

          <div className="mt-4 flex items-center gap-3">
            <label className="mr-auto text-sm font-semibold" htmlFor="cap">Caption chung</label>
            <span className="rounded-full bg-brand-soft px-2.5 py-1 text-xs font-semibold text-brand">Lấy từ captions.xlsx</span>
            <button className="min-h-11 rounded-lg px-3 text-sm font-semibold text-brand disabled:opacity-60" onClick={aiSuggest} disabled={aiBusy}>
              {aiBusy ? "AI đang viết…" : "AI gợi ý thêm"}
            </button>
          </div>
          <textarea id="cap" rows={8} className="mt-1 w-full rounded-lg border border-line p-3" value={caption} onChange={(e) => setCaption(e.target.value)} />
          <p className="text-xs text-mute">{[...caption].length} ký tự · {(caption.match(/#[\p{L}\p{N}_]+/gu) ?? []).length} hashtag</p>

          <p className="mt-4 text-sm font-semibold">Đăng lên</p>
          <ul className="mt-1 grid grid-cols-2 gap-2">
            {PLATFORMS.map((p) => (
              <li key={p}>
                <label className={`flex min-h-11 items-center gap-2 rounded-lg border border-line px-3 ${blocked(p) ? "text-mute" : ""}`}>
                  <input type="checkbox" className="size-5 accent-brand" disabled={blocked(p)} checked={picked.includes(p) && !blocked(p)} onChange={(e) => setPicked((x) => (e.target.checked ? [...x, p] : x.filter((y) => y !== p)))} />
                  {NAME[p]}
                  {!connected(p) && <span className="ml-auto text-xs">chưa kết nối</span>}
                  {connected(p) && p === "threads" && a.threadsTooLong && <span className="ml-auto text-xs text-bad">quá 500 ký tự</span>}
                </label>
              </li>
            ))}
          </ul>

          {picked.includes("youtube") && connected("youtube") && (
            <label className="mt-3 block text-sm">
              <span className="font-semibold">YouTube</span>
              <select className="ml-2 min-h-11 rounded-lg border border-line bg-surface px-2" value={privacy} onChange={(e) => setPrivacy(e.target.value)}>
                <option value="private">Riêng tư</option>
                <option value="unlisted">Không công khai</option>
                <option value="public">Công khai</option>
              </select>
            </label>
          )}

          <div className="mt-4 flex flex-wrap items-center gap-3">
            <label className="flex min-h-11 items-center gap-2"><input type="radio" className="accent-brand" checked={when === "now"} onChange={() => setWhen("now")} /> Đăng ngay</label>
            <label className="flex min-h-11 items-center gap-2"><input type="radio" className="accent-brand" checked={when === "later"} onChange={() => setWhen("later")} /> Đặt lịch</label>
            {when === "later" && <input type="datetime-local" className="min-h-11 rounded-lg border border-line px-2" value={at} onChange={(e) => setAt(e.target.value)} />}
          </div>
          <button
            className="mt-5 min-h-11 w-full rounded-lg bg-brand font-semibold text-white disabled:opacity-60"
            disabled={toPost.length === 0}
            onClick={() => {
              addTargets(video, toPost, when === "now" ? "2026-12-06T19:55" : at);
              onDone();
            }}
          >
            {when === "now" ? `Đăng ngay lên ${toPost.length} nền tảng` : `Xác nhận lịch cho ${toPost.length} nền tảng`}
          </button>
        </div>

        <div className="rounded-card border border-line bg-surface p-5">
          <p className="text-sm font-semibold">Xem trước từng nền tảng</p>
          <div className="mt-2 flex flex-wrap gap-1" role="tablist">
            {PLATFORMS.map((p) => (
              <button key={p} role="tab" aria-selected={tab === p} onClick={() => setTab(p)} className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${tab === p ? "bg-brand-soft text-brand" : "text-mute"}`}>
                {NAME[p]}
              </button>
            ))}
          </div>
          <div className="mt-3 rounded-lg bg-bg p-4 text-sm">
            {tab === "facebook" && <><p className="mb-2 text-xs text-mute">Dùng nguyên caption.</p><p className="whitespace-pre-wrap">{caption}</p></>}
            {tab === "instagram" && (
              <>
                {a.igDropped.length > 0 ? (
                  <p className="mb-2 rounded-lg bg-warn-soft p-2 text-xs text-warn">Instagram chỉ cho {MAX.igHashtags} hashtag: bỏ {a.igDropped.join(" ")}</p>
                ) : <p className="mb-2 text-xs text-mute">Hợp luật Instagram.</p>}
                <p className="whitespace-pre-wrap">{a.instagram}</p>
              </>
            )}
            {tab === "threads" && (
              <>
                <p className={`mb-2 rounded-lg p-2 text-xs ${a.threadsTooLong ? "bg-bad-soft text-bad" : "text-mute"}`}>
                  {a.threadsLen}/{MAX.threadsChars} ký tự{a.threadsTooLong ? ": quá dài, phần mềm sẽ gợi ý bản rút gọn để bạn duyệt." : "."}
                </p>
                <p className="whitespace-pre-wrap">{caption}</p>
              </>
            )}
            {tab === "youtube" && (
              <>
                <p className="text-xs text-mute">Tiêu đề (dòng đầu, tối đa {MAX.ytTitle} ký tự)</p>
                <p className="font-semibold">{a.youtubeTitle}</p>
                <p className="mt-3 text-xs text-mute">Mô tả</p>
                <p className="whitespace-pre-wrap">{caption}</p>
              </>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
