#!/usr/bin/env bash
# Đưa trang chủ, chính sách bảo mật và điều khoản (thư mục site/) lên Firebase Hosting.
# Chạy trong Google Cloud Shell:  bash trang-web.sh <PROJECT_ID>   (project đang chạy hàm đổi mã)
set -euo pipefail
PROJECT="${1:?Cần mã project, ví dụ: bash trang-web.sh content-publisher-4a54f}"
cd "$(dirname "$0")"
gcloud config set project "$PROJECT" >/dev/null
gcloud services enable firebasehosting.googleapis.com >/dev/null
npx -y firebase-tools@15 deploy --only hosting --project "$PROJECT"
echo
echo "Xong. Dán 3 link này vào Google Auth Platform > Branding:"
echo "  Application home page:        https://${PROJECT}.web.app/"
echo "  Application privacy policy:   https://${PROJECT}.web.app/privacy.html"
echo "  Application terms of service: https://${PROJECT}.web.app/terms.html"
echo "  Authorized domains (Add domain): ${PROJECT}.web.app"
