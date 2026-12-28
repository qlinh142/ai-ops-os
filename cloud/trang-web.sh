#!/usr/bin/env bash
# Đưa trang chủ, chính sách bảo mật và điều khoản (thư mục site/) lên Firebase Hosting, ở hai địa chỉ:
#  - https://<PROJECT>.web.app            (đã khai báo với Google)
#  - https://content-publisher-2026.web.app (trùng tên app "Content Publisher 2026", TikTok yêu cầu tên miền khớp tên app)
# Chạy trong Google Cloud Shell:  bash trang-web.sh <PROJECT_ID>   (project đang chạy hàm đổi mã)
set -euo pipefail
PROJECT="${1:?Cần mã project, ví dụ: bash trang-web.sh content-publisher-4a54f}"
SITE2=content-publisher-2026
cd "$(dirname "$0")"
gcloud config set project "$PROJECT" >/dev/null
gcloud services enable firebasehosting.googleapis.com >/dev/null
if ! npx -y firebase-tools@15 hosting:sites:get "$SITE2" --project "$PROJECT" >/dev/null 2>&1; then
  npx -y firebase-tools@15 hosting:sites:create "$SITE2" --project "$PROJECT" || {
    echo "Không tạo được trang $SITE2 (có thể tên đã có người dùng). Gửi lỗi này cho Claude."; exit 1; }
fi
npx -y firebase-tools@15 deploy --only hosting --project "$PROJECT"
echo
echo "Xong. Điền vào TikTok for Developers (App details):"
echo "  Web/Desktop URL:       https://$SITE2.web.app/"
echo "  Terms of Service URL:  https://$SITE2.web.app/terms.html"
echo "  Privacy Policy URL:    https://$SITE2.web.app/privacy.html"
