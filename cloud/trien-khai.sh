#!/usr/bin/env bash
# Triển khai hàm đổi mã của Content Publisher. Chạy trong Google Cloud Shell (đã đăng nhập sẵn, không cần khóa).
# Cách dùng:  bash trien-khai.sh <PROJECT_ID>
# App Secret chỉ gõ vào lời nhắc của lệnh `firebase functions:secrets:set`, không lưu ở file nào.
set -euo pipefail
PROJECT="${1:?Cần mã project, ví dụ: bash trien-khai.sh content-publisher-123}"
REGION=asia-southeast1
cd "$(dirname "$0")"

echo "== 1. Bật các dịch vụ cần thiết"
gcloud config set project "$PROJECT" >/dev/null
gcloud services enable cloudfunctions.googleapis.com run.googleapis.com cloudbuild.googleapis.com \
  artifactregistry.googleapis.com secretmanager.googleapis.com iamcredentials.googleapis.com \
  firebasestorage.googleapis.com storage.googleapis.com
# Project mới: Cloud Build chạy bằng tài khoản dịch vụ Compute mặc định, cần quyền build (nếu thiếu, triển khai báo lỗi build-service-account).
NUM=$(gcloud projects describe "$PROJECT" --format='value(projectNumber)')
gcloud projects add-iam-policy-binding "$PROJECT" --condition=None --quiet \
  --member="serviceAccount:${NUM}-compute@developer.gserviceaccount.com" \
  --role=roles/cloudbuild.builds.builder >/dev/null

echo "== 2. Mã app (không bí mật). Nền tảng chưa dùng thì bấm Enter để bỏ trống."
# Lần chạy trước đã lưu ở functions/.env (hoặc đọc từ hàm đang chạy): bấm Enter để giữ.
old_env() { grep -s "^$1=" functions/.env | head -n1 | cut -d= -f2- || true; }
ask() {
  local name="$1" hint="$2" cur v
  cur=$(old_env "$name")
  if [ -n "$cur" ]; then read -rp "$name ($hint) [Enter = giữ $cur]: " v; v="${v:-$cur}"
  else read -rp "$name ($hint): " v; fi
  printf -v "$name" '%s' "$v"
}
ask INSTAGRAM_APP_ID "Instagram app ID, mục Instagram > API setup with Instagram login"
ask THREADS_APP_ID "Threads App ID trong mục Threads của Meta App"
ask META_APP_ID "App ID chính của Meta App, dùng cho Facebook và Instagram Unified login"
ask TIKTOK_CLIENT_KEY "Client key của app TikTok, tab Production"
ask TIKTOK_SANDBOX_CLIENT_KEY "Client key tab Sandbox của app TikTok (để quay video nộp duyệt; không dùng thì gõ -)"
[ "$TIKTOK_SANDBOX_CLIENT_KEY" = "-" ] && TIKTOK_SANDBOX_CLIENT_KEY=""
EXCHANGE_URL="https://${REGION}-${PROJECT}.cloudfunctions.net/doima"
printf 'META_APP_ID=%s\nINSTAGRAM_APP_ID=%s\nTHREADS_APP_ID=%s\nTIKTOK_CLIENT_KEY=%s\nTIKTOK_SANDBOX_CLIENT_KEY=%s\nEXCHANGE_URL=%s\n' \
  "$META_APP_ID" "$INSTAGRAM_APP_ID" "$THREADS_APP_ID" "$TIKTOK_CLIENT_KEY" "$TIKTOK_SANDBOX_CLIENT_KEY" "$EXCHANGE_URL" > functions/.env

echo "== 3. Khóa bí mật (dán khi được hỏi, màn hình không hiện ký tự)"
# Nền tảng bỏ trống: đặt khóa là "-" (hàm hiểu là chưa thiết lập), để triển khai không đòi khóa.
# Khóa đã lưu từ lần chạy trước thì bấm Enter để giữ. Chỉ in số ký tự để kiểm tra, không in khóa.
secret() {
  if [ -z "$2" ]; then
    printf -- '-' | npx -y firebase-tools@15 functions:secrets:set "$1" --project "$PROJECT" --data-file=- >/dev/null
    return
  fi
  local old v
  old=$(gcloud secrets versions access latest --secret="$1" 2>/dev/null || true)
  while true; do
    if [ -n "$old" ] && [ "$old" != "-" ]; then
      read -rsp "Dán $1 rồi Enter (bỏ trống = giữ khóa đã lưu, ${#old} ký tự): " v; echo
      [ -z "$v" ] && { echo "  Giữ khóa cũ."; return; }
    else
      read -rsp "Dán $1 rồi Enter (màn hình không hiện ký tự): " v; echo
      [ -z "$v" ] && { echo "  Chưa nhận được gì, dán lại (chuột phải > Paste hoặc Ctrl+Shift+V)."; continue; }
    fi
    if [ "${#v}" -ne 32 ]; then
      read -rp "  Nhận ${#v} ký tự, khóa thường dài 32. Vẫn dùng? (y/N): " ok
      [ "$ok" = "y" ] || continue
    fi
    printf '%s' "$v" | npx -y firebase-tools@15 functions:secrets:set "$1" --project "$PROJECT" --data-file=- >/dev/null
    echo "  Đã lưu $1 (${#v} ký tự)."; return
  done
}
secret INSTAGRAM_APP_SECRET "$INSTAGRAM_APP_ID"
secret THREADS_APP_SECRET "$THREADS_APP_ID"
secret META_APP_SECRET "$META_APP_ID"
secret TIKTOK_CLIENT_SECRET "$TIKTOK_CLIENT_KEY"
secret TIKTOK_SANDBOX_CLIENT_SECRET "$TIKTOK_SANDBOX_CLIENT_KEY"

echo "== 4. Kho tạm cho video Threads và Instagram: tự xóa sau 1 ngày"
BUCKET=$(gcloud storage buckets list --format='value(name)' | grep -E 'firebasestorage\.app$|appspot\.com$' | head -n1 || true)
if [ -z "$BUCKET" ]; then
  echo "Chưa có kho Firebase Storage. Mở Firebase Console > Storage > Get started, rồi chạy lại lệnh này."; exit 1
fi
gcloud storage buckets update "gs://$BUCKET" --lifecycle-file=functions/lifecycle.json
# Kho riêng cho TikTok kéo video (PULL_FROM_URL): đọc công khai từng file (không liệt kê được), video tạm tự xóa sau 1 ngày.
# Địa chỉ https://storage.googleapis.com/$PROJECT-tiktok/ phải được xác minh trong TikTok for Developers (URL properties).
TT="$PROJECT-tiktok"
gcloud storage buckets describe "gs://$TT" >/dev/null 2>&1 || \
  gcloud storage buckets create "gs://$TT" --location="$REGION" --uniform-bucket-level-access
gcloud storage buckets add-iam-policy-binding "gs://$TT" --member=allUsers \
  --role=roles/storage.legacyObjectReader >/dev/null
gcloud storage buckets update "gs://$TT" --lifecycle-file=functions/lifecycle-tiktok.json
NUM=$(gcloud projects describe "$PROJECT" --format='value(projectNumber)')
SA="${NUM}-compute@developer.gserviceaccount.com"
# Cho hàm tự ký địa chỉ tạm (signBlob) bằng chính tài khoản dịch vụ của nó.
gcloud iam service-accounts add-iam-policy-binding "$SA" --member="serviceAccount:$SA" \
  --role=roles/iam.serviceAccountTokenCreator >/dev/null

echo "== 5. Dựng và triển khai"
(cd functions && npm ci && npm test && npm run build)
npx -y firebase-tools@15 deploy --only functions --project "$PROJECT"

echo
echo "Xong. Địa chỉ hàm: $EXCHANGE_URL"
echo "Khai báo trong Meta App:"
[ -n "$INSTAGRAM_APP_ID" ] && echo "  Instagram > Business login settings > OAuth redirect URIs: $EXCHANGE_URL/instagram"
[ -n "$THREADS_APP_ID" ] && echo "  Threads > Redirect Callback URLs:                         $EXCHANGE_URL/threads"
[ -n "$META_APP_ID" ] && echo "  Facebook Login for Business > Valid OAuth Redirect URIs:  $EXCHANGE_URL/meta"
echo "Thêm secret EXCHANGE_URL=$EXCHANGE_URL vào GitHub (cùng INSTAGRAM_APP_ID hoặc INSTAGRAM_CONFIG_ID, THREADS_APP_ID)."
echo "App Meta mới (không có Instagram Login): Instagram dùng Unified login, đường chuyển về chung $EXCHANGE_URL/meta."
