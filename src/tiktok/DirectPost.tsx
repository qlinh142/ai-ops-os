import { useEffect, useState } from "react";

import {
  api,
  errorText,
  type TikTokCreatorInfo,
  type TikTokPostInfo,
} from "../lib/api";

/** Tên các chế độ xem của TikTok. */
const PRIVACY: Record<string, string> = {
  PUBLIC_TO_EVERYONE: "Mọi người",
  MUTUAL_FOLLOW_FRIENDS: "Bạn bè",
  FOLLOWER_OF_CREATOR: "Người theo dõi",
  SELF_ONLY: "Chỉ mình tôi",
};

const MAX_TITLE = 2200;

/** Số ký tự theo cách TikTok đếm (UTF-16). */
const utf16 = (s: string) => s.length;

/**
 * Hộp đăng thẳng lên TikTok (0.0.55), theo Content Sharing Guidelines của TikTok: hiện kênh nhận bài, caption
 * sửa được, người dùng tự chọn chế độ xem (không chọn sẵn), bình luận/duet/stitch không bật sẵn, khai báo nội
 * dung thương mại, xem lại video, câu đồng ý chính sách nhạc ngay trên nút Đăng. Lõi kiểm lại trước khi gửi.
 */
export function DirectPostPanel({
  postId,
  caption,
  fileName,
  onDone,
  onCancel,
}: {
  postId: string;
  caption: string;
  fileName?: string;
  onDone: () => void;
  onCancel: () => void;
}) {
  const [creator, setCreator] = useState<TikTokCreatorInfo | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [title, setTitle] = useState(caption);
  const [privacy, setPrivacy] = useState("");
  const [comment, setComment] = useState(false);
  const [duet, setDuet] = useState(false);
  const [stitch, setStitch] = useState(false);
  const [commercial, setCommercial] = useState(false);
  const [ownBrand, setOwnBrand] = useState(false);
  const [branded, setBranded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetchCreator = () =>
    api
      .tiktokCreatorInfo()
      .then(setCreator, (e: unknown) => setLoadError(errorText(e)));
  const load = () => {
    setLoadError(null);
    setCreator(null);
    void fetchCreator();
  };
  useEffect(() => {
    void fetchCreator();
    // Chỉ hỏi một lần khi mở hộp; nút Thử lại hỏi lại.
  }, []);

  // Hợp tác trả phí không được để "Chỉ mình tôi": khi bật hợp tác thì bỏ lựa chọn đó nếu đang chọn.
  const setBrandedChecked = (on: boolean) => {
    setBranded(on);
    if (on && commercial && privacy === "SELF_ONLY") setPrivacy("");
  };
  const setCommercialOn = (on: boolean) => {
    setCommercial(on);
    if (on && branded && privacy === "SELF_ONLY") setPrivacy("");
  };

  const tooLong = utf16(title) > MAX_TITLE;
  const commercialIncomplete = commercial && !ownBrand && !branded;
  const canPost =
    !!creator && !busy && privacy !== "" && !tooLong && !commercialIncomplete;

  async function post() {
    if (!canPost) return;
    setBusy(true);
    setError(null);
    const info: TikTokPostInfo = {
      title,
      privacy_level: privacy,
      allow_comment: comment,
      allow_duet: duet,
      allow_stitch: stitch,
      brand_organic: commercial && ownBrand,
      brand_content: commercial && branded,
    };
    try {
      await api.tiktokDirectPost(postId, info);
      onDone();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  }

  const label =
    commercial && branded
      ? 'Video sẽ được gắn nhãn "Hợp tác trả phí".'
      : commercial && ownBrand
        ? 'Video sẽ được gắn nhãn "Nội dung quảng cáo".'
        : null;

  return (
    <div
      className="mt-2 rounded-card border border-line bg-surface p-3 text-sm"
      aria-label="Đăng thẳng lên TikTok"
    >
      <h3 className="font-semibold">Đăng thẳng lên TikTok</h3>
      {!creator && !loadError && (
        <p className="mt-2 text-mute">Đang hỏi TikTok thông tin kênh…</p>
      )}
      {loadError && (
        <div role="alert" className="mt-2 rounded-lg bg-bad-soft p-2 text-bad">
          {loadError}{" "}
          <button className="font-semibold underline" onClick={load}>
            Thử lại
          </button>
        </div>
      )}
      {creator && (
        <div className="mt-2 grid gap-3">
          <p>
            Đăng lên kênh{" "}
            <span className="font-semibold">
              {creator.nickname || "(không tên)"}
            </span>
            {creator.username && (
              <span className="text-mute"> @{creator.username}</span>
            )}
          </p>

          <div>
            <p className="font-semibold">Video</p>
            <div className="mt-1 flex flex-wrap items-center gap-2">
              <span className="text-mute">{fileName ?? "Video của bài"}</span>
              <button
                className="min-h-11 rounded-lg border border-line px-3 font-semibold"
                onClick={() =>
                  void api
                    .tiktokOpenVideo(postId)
                    .catch((e: unknown) => setError(errorText(e)))
                }
              >
                Mở video để xem lại
              </button>
            </div>
            {creator.max_video_post_duration_sec > 0 && (
              <p className="mt-1 text-xs text-mute">
                Kênh này đăng được video dài tối đa{" "}
                {creator.max_video_post_duration_sec} giây.
              </p>
            )}
          </div>

          <label className="grid gap-1">
            <span className="font-semibold">Caption</span>
            <textarea
              className="min-h-24 rounded-lg border border-line p-2"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
            <span className={`text-xs ${tooLong ? "text-bad" : "text-mute"}`}>
              {utf16(title)}/{MAX_TITLE} ký tự
            </span>
          </label>

          <label className="grid gap-1">
            <span className="font-semibold">Ai được xem video này</span>
            <select
              className="min-h-11 rounded-lg border border-line px-2"
              value={privacy}
              onChange={(e) => setPrivacy(e.target.value)}
            >
              <option value="" disabled>
                Chọn chế độ xem…
              </option>
              {creator.privacy_level_options.map((p) => {
                const blocked = p === "SELF_ONLY" && commercial && branded;
                return (
                  <option
                    key={p}
                    value={p}
                    disabled={blocked}
                    title={
                      blocked
                        ? "Nội dung hợp tác trả phí không thể để riêng tư."
                        : undefined
                    }
                  >
                    {PRIVACY[p] ?? p}
                    {blocked ? " (không dùng được với nội dung hợp tác)" : ""}
                  </option>
                );
              })}
            </select>
          </label>

          <fieldset className="grid gap-1">
            <legend className="font-semibold">Cho phép người khác</legend>
            {(
              [
                ["Bình luận", comment, setComment, creator.comment_disabled],
                ["Duet", duet, setDuet, creator.duet_disabled],
                ["Stitch", stitch, setStitch, creator.stitch_disabled],
              ] as const
            ).map(([name, on, set, off]) => (
              <label
                key={name}
                className={`flex min-h-9 items-center gap-2 ${off ? "text-mute" : ""}`}
                title={
                  off ? `Bạn đang tắt ${name} trong cài đặt TikTok.` : undefined
                }
              >
                <input
                  type="checkbox"
                  checked={on && !off}
                  disabled={off}
                  onChange={(e) => set(e.target.checked)}
                />
                {name}
                {off && (
                  <span className="text-xs">(đang tắt trong TikTok)</span>
                )}
              </label>
            ))}
          </fieldset>

          <fieldset className="grid gap-1">
            <label className="flex min-h-9 items-center gap-2 font-semibold">
              <input
                type="checkbox"
                checked={commercial}
                onChange={(e) => setCommercialOn(e.target.checked)}
              />
              Khai báo nội dung thương mại
            </label>
            <p className="text-xs text-mute">
              Bật nếu video quảng bá bạn, thương hiệu, sản phẩm hoặc dịch vụ.
            </p>
            {commercial && (
              <div className="ml-6 grid gap-1">
                <label className="flex min-h-9 items-center gap-2">
                  <input
                    type="checkbox"
                    checked={ownBrand}
                    onChange={(e) => setOwnBrand(e.target.checked)}
                  />
                  Thương hiệu của bạn (quảng bá chính bạn hoặc doanh nghiệp của
                  bạn)
                </label>
                <label className="flex min-h-9 items-center gap-2">
                  <input
                    type="checkbox"
                    checked={branded}
                    onChange={(e) => setBrandedChecked(e.target.checked)}
                  />
                  Nội dung hợp tác (quảng bá thương hiệu khác)
                </label>
                {label && <p className="text-xs">{label}</p>}
                {commercialIncomplete && (
                  <p className="text-xs text-warn">
                    Chọn ít nhất một mục để biết video quảng bá cho ai.
                  </p>
                )}
              </div>
            )}
          </fieldset>

          <p className="text-xs text-mute">
            Khi bấm Đăng, bạn đồng ý với{" "}
            {commercial && branded && (
              <>
                <button
                  className="font-semibold underline"
                  onClick={() => void api.tiktokOpenPolicy("branded")}
                >
                  Chính sách nội dung có thương hiệu
                </button>{" "}
                và{" "}
              </>
            )}
            <button
              className="font-semibold underline"
              onClick={() => void api.tiktokOpenPolicy("music")}
            >
              Xác nhận sử dụng nhạc
            </button>{" "}
            của TikTok.
          </p>
          <p className="text-xs text-mute">
            Sau khi đăng, TikTok cần vài phút xử lý trước khi video hiện trên
            kênh. Phần mềm sẽ báo khi xong.
          </p>

          {error && (
            <p role="alert" className="rounded-lg bg-bad-soft p-2 text-bad">
              {error}
            </p>
          )}
          {busy && (
            <p role="status" className="rounded-lg bg-info-soft p-2">
              Đang gửi video lên TikTok… Video lớn có thể mất vài phút.
            </p>
          )}

          <div className="flex flex-wrap items-center gap-2">
            <button
              className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-50"
              disabled={!canPost}
              title={privacy === "" ? "Chọn chế độ xem trước." : undefined}
              onClick={() => void post()}
            >
              Đăng
            </button>
            <button
              className="min-h-11 px-3 font-semibold"
              disabled={busy}
              onClick={onCancel}
            >
              Hủy
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
