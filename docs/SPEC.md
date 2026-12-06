# CLAUDE HANDOFF — AI OPS OS CHO VIRAL ID VN & PHÒNG CHỜ

**Mục tiêu:** Xây một ứng dụng All-in-One nội bộ để tự động hóa research → content → phân phối → tư vấn khách hàng → tracking lead → báo cáo cho nhiều business, trước mắt gồm **Viral ID VN** và **Phòng chờ sân bay**.

**Nguyên tắc thiết kế:**
- AI dùng cho các bước cần hiểu ngữ cảnh, nghiên cứu, phân loại, viết nội dung và tư vấn.
- Code/workflow dùng cho các bước lặp lại, cần chính xác và ổn định: schedule, API, logging, tracking, render ảnh, CRM, báo cáo số liệu.
- Không dùng browser bot để lách anti-spam, giả hành vi người dùng hoặc cố né khóa tài khoản. Với Facebook Group không có quyền/API phù hợp, dùng **assisted posting / human-in-the-loop**.
- Hệ thống phải multi-business ngay từ đầu: cùng một core, mỗi business chỉ khác config, knowledge base, campaign, channel, CTA và reporting.

---

## 1. Bối cảnh sử dụng

### Business 1 — Viral ID VN
Use case đầu tiên:
- Tìm các group Facebook phù hợp để seeding dịch vụ booking KOL/KOC.
- Dùng một content đã được duyệt và **khóa cố định** cho đến khi admin ra lệnh thay đổi.
- Ảnh creative phải luôn có:
  - Website: **viral.id.vn**
  - Zalo: **0973148084**
- Theo dõi bài đã đăng, group nào hiệu quả, lead đến từ đâu.
- Tự động tư vấn khách ở Zalo OA / Facebook Page Inbox và điều hướng về website.
- Mỗi **20:00 thứ Bảy** gửi báo cáo tuần: số bài đã đăng, số conversation, lead, qualified lead, khách chốt và doanh thu theo từng channel.

### Business 2 — Phòng chờ sân bay
Dùng cùng core nhưng thay knowledge/campaign:
- Tìm các community về du lịch, vé máy bay, visa, frequent flyer…
- Content về lounge / fast track / meet & assist.
- Sales agent hỏi tối thiểu: sân bay, ngày bay, số khách, nhu cầu dịch vụ.
- Điều hướng về website / booking flow tương ứng.
- Báo cáo channel → lead → booking → revenue tương tự Viral ID.

---

## 2. Mục tiêu sản phẩm

Xây một dashboard nội bộ tên tạm:

> **AI Ops OS**

Một người có thể vận hành nhiều business từ một nơi.

Dashboard phải cho phép chuyển context:

```text
Business Selector
├── Viral ID VN
└── Phòng chờ sân bay
```

Khi đổi business, hệ thống tự đổi:
- Knowledge base
- Campaign
- CTA
- Website
- Hotline/Zalo
- Facebook Page / Zalo OA
- Group database
- Sales script
- Report

---

## 3. Kiến trúc tổng thể đề xuất

```text
                         AI OPS OS
                            │
        ┌───────────────────┼───────────────────┐
        │                   │                   │
   Research Agent      Content Engine      Sales Agent
        │                   │                   │
   Group Database       Campaign DB        Knowledge Base
        │                   │                   │
        └──────────────┬────┴────┬──────────────┘
                       │ Workflow │
                       │  Engine  │
                       └────┬─────┘
                            │
          ┌─────────────────┼──────────────────┐
          │                 │                  │
 Facebook / IG           Zalo OA            Website
          │                 │                  │
          └─────────────────┴──────────┬───────┘
                                     │
                                Lead / CRM
                                     │
                               Event Tracking
                                     │
                           Analytics + Report
```

### Stack ưu tiên

**Frontend / Control Center**
- Next.js
- TypeScript
- Tailwind/shadcn hoặc UI framework gọn

**Backend / Database**
- Supabase/Postgres
- Auth riêng cho admin/team
- Row Level Security nếu Supabase

**Workflow**
- n8n cho cron, webhook, API orchestration
- Business logic quan trọng vẫn đặt trong backend/service layer, không nhét toàn bộ vào n8n

**AI**
- Claude: research, phân tích, báo cáo, reasoning dài
- GPT/OpenAI: content, classification, sales response hoặc tùy benchmark thực tế
- Có AI gateway/service riêng để sau này thay model dễ dàng

**Creative**
- AI có thể tạo background/visual
- Text quan trọng phải render bằng code (Sharp/Canvas/HTML → image), không để image model tự viết URL/số điện thoại

---

## 4. Các module phải xây

### Module A — Business Configuration

Mỗi business có config:

```text
business_id
name
brand_name
website
zalo_contact
facebook_page_id
zalo_oa_id
primary_offer
cta_text
brand_voice
sales_rules
knowledge_base_id
active_campaign_id
```

Admin có thể bật/tắt business.

---

### Module B — Research / Group Database

Mục tiêu: quản lý danh sách Facebook Group/community tiềm năng.

Không search lại từ đầu mỗi lần đăng.

Schema đề xuất:

```text
groups
- id
- business_id
- platform
- name
- url
- category
- member_count_estimate
- target_audience
- posting_rules
- allow_promo
- priority_score
- status: candidate / approved / active / paused / blacklist
- last_checked_at
- last_posted_at
- notes
```

Performance fields:

```text
- posts_count
- clicks_count
- conversations_count
- leads_count
- qualified_leads_count
- won_customers_count
- revenue
```

Research Agent nhiệm vụ:
1. Tìm candidate group/community theo bộ keyword.
2. Tóm tắt audience và nội quy nếu xác định được.
3. Gán score.
4. Không tự activate group; admin approve trước khi dùng.

Ví dụ keyword Viral ID:
- booking KOL KOC
- thuê KOC
- creator marketing
- affiliate Việt Nam
- chủ shop online
- TikTok seller
- marketing community

---

### Module C — Campaign & Content Library

Khái niệm trung tâm:

```text
Campaign
└── Content Version
```

Ví dụ:

```text
Campaign: Booking KOL/KOC
Version: V1
Status: LOCKED
```

Khi status = LOCKED:
- Scheduler chỉ được dùng nội dung này.
- AI không tự rewrite.
- AI không tự đổi CTA.
- Chỉ admin mới tạo/approve version mới.

Schema:

```text
campaigns
- id
- business_id
- name
- objective
- status
- active_content_version_id
- start_at
- end_at

content_versions
- id
- campaign_id
- version
- body_text
- headline
- image_template_id
- cta_url
- zalo_contact
- approval_status
- locked
- created_by
- approved_by
- created_at
```

### Viral ID creative bắt buộc

Mọi ảnh của campaign này phải có text render chính xác:

```text
viral.id.vn
Zalo: 0973148084
```

Không giao phần text này cho image generation model.

---

### Module D — Posting Queue

Mục tiêu: điều phối seeding nhưng không tạo spam bot.

Schema:

```text
posting_queue
- id
- business_id
- campaign_id
- group_id
- scheduled_at
- content_version_id
- creative_id
- mode: api / assisted
- status: pending / ready / posted / skipped / failed
- posted_at
- post_url
- operator_id
- notes
```

#### Mode 1 — API Publish
Chỉ dùng khi platform + quyền app thực tế cho phép.

#### Mode 2 — Assisted Publish
Đây là default cho Facebook Group.

Flow:

```text
Scheduler
→ chọn group đến lượt
→ tạo task
→ dashboard hiển thị:
   - content
   - creative
   - group URL
   - lần đăng gần nhất
→ nút COPY CONTENT
→ nút OPEN GROUP
→ operator tự kiểm tra và post
→ operator bấm MARK AS POSTED
→ nhập post URL nếu có
```

Hệ thống không được:
- dùng browser automation để giả người dùng đăng hàng loạt;
- tối ưu delay nhằm né cơ chế anti-spam;
- tự động vượt captcha / checkpoint / account restriction.

Thay vào đó hệ thống được phép:
- chống đăng trùng;
- không schedule group quá gần nhau theo policy nội bộ;
- dừng group có hiệu suất thấp;
- cảnh báo group cấm quảng cáo;
- yêu cầu human approval.

---

### Module E — Zalo Sales Agent

Ưu tiên Zalo Official Account thay vì tài khoản cá nhân.

Flow:

```text
User nhắn Zalo OA
→ webhook
→ tạo/find conversation
→ intent classification
→ retrieve knowledge
→ AI trả lời
→ hỏi qualification questions
→ tạo/update lead
→ gửi CTA về website
→ khi cần → human handoff
```

Lead stages:

```text
new
contacted
qualified
proposal
won
lost
```

AI phải handoff sang người thật khi:
- confidence thấp;
- khách yêu cầu deal đặc biệt;
- khiếu nại;
- hợp đồng/pháp lý;
- câu hỏi ngoài knowledge base;
- yêu cầu cam kết về giá mà hệ thống chưa có rule.

---

### Module F — Facebook Page / Messenger Sales Agent

Flow tương tự Zalo:

```text
Messenger webhook
→ conversation
→ intent
→ knowledge retrieval
→ AI reply
→ qualify
→ CRM
→ CTA website
→ human handoff khi cần
```

Không dùng account Facebook cá nhân để auto-DM.

---

### Module G — Lead / CRM

Schema tối thiểu:

```text
leads
- id
- business_id
- name
- phone
- email
- platform_user_id
- source_channel
- source_group_id
- source_post_id
- source_campaign_id
- source_content_version_id
- landing_url
- utm_source
- utm_medium
- utm_campaign
- stage
- estimated_value
- won_value
- owner
- created_at
- updated_at
```

Conversation table:

```text
conversations
- id
- lead_id
- channel
- external_thread_id
- started_at
- last_message_at
- ai_handled
- human_handoff
- outcome
```

---

## 5. Attribution / Tracking

Đây là phần bắt buộc.

Mỗi post/campaign/group phải có URL riêng.

Ví dụ:

```text
https://viral.id.vn/booking
?src=facebook
&group=abc-koc
&campaign=booking-koc
&post=92831
```

Hoặc dùng internal tracking ID ngắn gọn.

Pipeline cần đo:

```text
Post
→ Click
→ Conversation
→ Lead
→ Qualified Lead
→ Customer
→ Revenue
```

Không chỉ báo “đã đăng bao nhiêu bài”.

Mục tiêu cuối cùng là biết:
- group nào tạo lead;
- channel nào chốt tốt;
- campaign/content nào tạo revenue;
- group nào nên pause;
- nguồn nào có CAC/hiệu suất tốt nhất.

---

## 6. Weekly Report

Schedule:

```text
20:00 mỗi Thứ Bảy
Timezone: Asia/Ho_Chi_Minh
```

Luồng:

```text
Cron
→ query dữ liệu tuần từ Postgres
→ backend tự tính metric
→ gửi structured JSON cho Claude
→ Claude chỉ phân tích/viết report
→ gửi report qua channel đã cấu hình
```

Claude không được tự tính số liệu từ raw text nếu backend có thể tính bằng SQL.

Report tối thiểu:

```text
1. Tổng số bài đã đăng
2. Số group đã hoạt động
3. Conversation theo channel
4. Leads theo channel
5. Qualified leads theo channel
6. Won customers theo channel
7. Revenue theo channel
8. Top 5 group hiệu quả
9. Bottom group / nhóm nên pause
10. Top campaign/content
11. So sánh với tuần trước
12. Đề xuất hành động tuần tới
```

Ví dụ:

```text
Viral ID — Weekly Growth Report

Facebook Group:
- 47 bài
- 19 group
- 34 conversations
- 15 qualified leads
- 4 khách chốt

Zalo:
- 28 conversations
- 17 qualified leads
- 7 khách chốt

Top group:
- ABC KOC Việt Nam: 3 bài → 5 leads → 2 khách

Recommendation:
- tăng ưu tiên ABC KOC Việt Nam
- pause 8 group không có lead 4 tuần liên tiếp
- giữ Content V1 vì conversion vẫn tốt
```

---

## 7. Control Center UI

### Trang 1 — Overview
Cards:
- Posts this week
- Conversations
- Leads
- Qualified leads
- Customers won
- Revenue
- Conversion rate

Charts:
- Leads by channel
- Revenue by channel
- Leads by day

### Trang 2 — Research / Groups
Table:
- group
- audience
- size
- rules
- priority
- last post
- leads
- revenue
- status

Actions:
- approve
- pause
- blacklist
- open group

### Trang 3 — Campaigns
- active campaign
- active locked content
- preview creative
- create V2
- approve V2
- rollback version

### Trang 4 — Posting Queue
- today
- upcoming
- posted
- failed/skipped
- assisted posting UI

### Trang 5 — Conversations
- Zalo
- Messenger
- AI/human status
- handoff queue

### Trang 6 — Leads / CRM
Kanban:

```text
New → Qualified → Proposal → Won / Lost
```

### Trang 7 — Reports
- weekly report archive
- channel comparison
- group ranking
- campaign ranking

### Trang 8 — Settings
- business config
- AI models
- API credentials
- webhook status
- notification channel
- user/team roles

---

## 8. MVP — Thứ tự triển khai

### Phase 1 — Core Control Center
Build:
- auth
- business selector
- database schema
- dashboard shell
- settings

**Done khi:** có thể tạo 2 business và chuyển context độc lập.

### Phase 2 — Group DB + Campaign + Assisted Posting
Build:
- group database
- campaign/content version
- LOCKED content
- creative rendering
- posting queue
- Copy + Open Group + Mark Posted

**Đây là MVP sử dụng được đầu tiên.**

### Phase 3 — CRM + Attribution
Build:
- tracking URL
- event log
- lead database
- source attribution
- conversion funnel

### Phase 4 — Zalo Sales Agent
Build:
- webhook
- conversation store
- knowledge retrieval
- response agent
- lead qualification
- human handoff

### Phase 5 — Facebook Messenger Sales Agent
Tương tự Phase 4.

### Phase 6 — Weekly Report
Build:
- SQL metrics
- weekly cron
- Claude analysis
- report delivery

### Phase 7 — Research Agent
Build:
- keyword set theo business
- candidate discovery
- enrichment
- score
- admin approval

### Phase 8 — Optimization Agent
Chỉ làm sau khi có dữ liệu thật.

Agent có thể đề xuất:
- group nên tăng/giảm ưu tiên;
- campaign nên giữ/đổi;
- channel nào hiệu quả;
- thời điểm nào hiệu quả.

Không cho AI tự thay strategy production nếu chưa có approval.

---

## 9. Knowledge Base

Mỗi business có KB riêng.

### Viral ID KB nên có
- Viral ID là gì
- dịch vụ booking KOL/KOC
- quy trình booking
- ngành hàng hỗ trợ
- cách báo giá
- FAQ
- chính sách
- website
- CTA
- rule: khi nào chuyển người thật

### Phòng chờ KB nên có
- sân bay
- lounge
- fast track
- meet & assist
- điều kiện sử dụng
- giá / rule lấy giá
- số khách
- thời gian
- FAQ
- chính sách hủy
- quy trình booking

KB phải versioned.

---

## 10. AI Guardrails

AI không được:
- tự thay content LOCKED;
- tự bịa giá;
- tự tạo promotion chưa được duyệt;
- cam kết dịch vụ ngoài KB;
- tự đổi website / số Zalo;
- tự post vào Facebook Group bằng bot giả user;
- tự liên hệ hàng loạt bằng tài khoản cá nhân;
- tự thay đổi campaign production mà không approval.

AI được:
- phân loại intent;
- trả lời theo KB;
- hỏi qualification questions;
- tóm tắt conversation;
- tạo draft content/version mới;
- research candidate;
- viết report từ dữ liệu đã tính sẵn;
- đề xuất optimization.

---

## 11. Security tối thiểu

- Secrets chỉ lưu server-side / secret manager.
- Không đưa Facebook/Zalo/API token vào frontend.
- RBAC cho admin/operator.
- Audit log cho:
  - đổi content version;
  - đổi config;
  - mark posted;
  - đổi lead stage;
  - human handoff.
- Rate-limit public webhook endpoints.
- Verify webhook signatures nếu platform hỗ trợ.
- Sanitize input trước khi đưa vào AI.
- Không log toàn bộ token hoặc secret.
- Có kill-switch tắt từng integration/business.

---

## 12. Event Model

Tạo bảng events dùng chung:

```text
events
- id
- business_id
- type
- channel
- campaign_id
- content_version_id
- group_id
- lead_id
- conversation_id
- external_id
- metadata_json
- created_at
```

Event types ví dụ:

```text
post_scheduled
post_published
post_skipped
link_clicked
conversation_started
message_received
ai_replied
human_handoff
lead_created
lead_qualified
proposal_sent
customer_won
customer_lost
payment_recorded
```

Analytics/report ưu tiên đọc từ event model này.

---

## 13. Definition of Done cho MVP đầu tiên

MVP coi là usable khi admin có thể:

1. Login.
2. Chọn Viral ID VN hoặc Phòng chờ.
3. Tạo/import danh sách group.
4. Tạo Campaign.
5. Lock một content version.
6. Generate creative có text chuẩn.
7. Schedule assisted posting.
8. Mở dashboard mỗi ngày và thấy các group cần đăng.
9. Copy content + mở group.
10. Mark bài đã đăng.
11. Hệ thống lưu post URL/thời gian/group/campaign.
12. Tạo tracking link riêng cho từng post.
13. Tạo lead và gắn đúng nguồn.
14. Xem funnel theo channel/group/campaign.
15. Xem báo cáo tuần từ dữ liệu thật.

Zalo/Messenger automation có thể triển khai ngay sau MVP core nếu credentials/API đã sẵn sàng.

---

## 14. Yêu cầu với Claude Code khi triển khai

Claude cần làm theo nguyên tắc:

1. **Đọc toàn bộ tài liệu này trước khi code.**
2. Trước khi viết code, tạo:
   - `ARCHITECTURE.md`
   - `DATABASE_SCHEMA.md`
   - `IMPLEMENTATION_PLAN.md`
   - `.env.example`
3. Chia implementation theo phase, không code cả hệ thống một lần.
4. Sau mỗi phase:
   - chạy test;
   - chạy lint/typecheck;
   - cập nhật docs;
   - liệt kê phần đã xong và phần còn thiếu.
5. Mọi external integration phải qua adapter/service riêng.
6. Không hard-code business logic của Viral ID vào core.
7. Mọi bảng chính đều phải có `business_id` nếu dữ liệu thuộc một business.
8. Content version phải immutable sau khi APPROVED + LOCKED.
9. Report metrics phải do SQL/backend tính, không để LLM tự suy đoán.
10. Ưu tiên reliability và auditability hơn automation tối đa.

---

## 15. Prompt khởi động cho Claude Code

Dán nguyên đoạn này vào Claude Code sau khi đặt file spec trong project:

> Hãy đọc toàn bộ file `Claude_Handoff_AI_Ops_OS_ViralID_PhongCho.md` trước khi làm bất kỳ thay đổi nào. Đây là specification chính của dự án.
>
> Mục tiêu là xây một internal multi-business AI Operations OS cho Viral ID VN và dịch vụ Phòng chờ sân bay. Không build như hai app riêng; phải có shared core và business-specific configuration.
>
> Trước tiên, chưa viết implementation ngay. Hãy:
> 1. Phân tích requirements.
> 2. Đề xuất architecture cụ thể với Next.js + TypeScript + Supabase/Postgres + n8n.
> 3. Thiết kế database schema multi-tenant theo `business_id`.
> 4. Tạo `ARCHITECTURE.md`, `DATABASE_SCHEMA.md`, `IMPLEMENTATION_PLAN.md` và `.env.example`.
> 5. Chia roadmap theo các phase trong specification.
> 6. Chỉ sau khi tài liệu kiến trúc hoàn chỉnh mới bắt đầu Phase 1.
>
> Quy tắc bắt buộc:
> - Không dùng browser automation để lách anti-spam hoặc giả người dùng đăng Facebook Group hàng loạt.
> - Facebook Group mặc định dùng assisted posting/human-in-the-loop trừ khi có API + permission chính thức phù hợp.
> - AI không được tự sửa content đang LOCKED.
> - Mọi URL, số điện thoại, giá và CTA quan trọng phải lấy từ cấu hình/database, không để model tự bịa.
> - External integrations phải đi qua adapter/service layer.
> - Report số liệu phải tính bằng backend/SQL; Claude chỉ phân tích và viết diễn giải.
> - Tất cả secrets server-side.
> - Sau mỗi phase chạy test, lint, typecheck và cập nhật tài liệu.
>
> Hãy bắt đầu bằng phần kiến trúc và kế hoạch triển khai, chưa code Phase 1 cho đến khi đã trình bày đầy đủ cấu trúc thư mục, data model, service boundaries và dependency cần dùng.

---

## 16. Mục tiêu dài hạn

Sau khi core chạy ổn định, hệ thống có thể mở rộng thành company-wide AI Ops OS:

```text
AI Ops OS
├── Viral ID
├── Airport Lounge
├── Mimi Trip
├── App Studio
└── Các business khác
```

Shared capabilities:
- Research
- Content
- Creative
- Distribution
- CRM
- AI Sales
- Analytics
- Reporting
- Knowledge Base
- Automation

Mục tiêu không phải “AI làm mọi thứ”, mà là:

> **một team nhỏ có thể vận hành nhiều business với quy trình chuẩn hóa, dữ liệu tập trung và AI hỗ trợ đúng những bước cần intelligence.**

