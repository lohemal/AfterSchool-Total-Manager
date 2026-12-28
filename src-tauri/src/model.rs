//! 화면과 주고받는 자료 구조. 필드 이름은 프런트엔드에서 그대로 쓰도록 camelCase.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Year {
    pub id: i64,
    pub year: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub data_version: i64,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: i64,
    pub year_id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub data_version: i64,
    pub is_current: bool,
    pub note: String,
    /// 이 작업공간의 부서 수 / 수강 수 — 목록에서 한눈에 보기 위한 값
    pub department_count: i64,
    pub enrollment_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInput {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Student {
    pub id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub note: String,
    /// 이 학생에게 유효한 지원제도 코드 목록 (`VOUCHER`, `FREE_VOUCHER`)
    pub programs: Vec<String>,
    /// 전출일. `None` 이면 재학. 상태는 이 날짜와 오늘로 **판정한다**.
    pub transfer_out_date: Option<String>,
    /// `재학` · `전출 예정` · `전출` — 오늘 기준으로 낸 값이라 저장하지 않는다.
    pub enrolment: String,
    /// 주 연락처 · 보조 연락처 (v0.1.16). 없으면 빈 글
    pub phone: String,
    pub phone2: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentInput {
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentFilter {
    /// 자격 판정 기준이 되는 작업공간. 없으면 학년도 전체에서 한 번이라도 자격이 있으면 표시
    pub workspace_id: Option<i64>,
    pub grade: Option<i64>,
    pub class_no: Option<String>,
    pub student_no: Option<i64>,
    pub name: Option<String>,
    /// 지원유형 필터: `VOUCHER` | `FREE_VOUCHER` | `BOTH` | `NONE`
    pub program: Option<String>,
    /// 이름·비고 통합 검색어
    pub query: Option<String>,
    /// 재학상태 필터: `ATTENDING` | `LEAVING` | `LEFT`. 없으면 모두.
    ///
    /// 전출 학생도 기록 보존을 위해 **기본값은 모두 보이는 것**이다.
    pub enrolment: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Eligibility {
    pub id: i64,
    pub student_id: i64,
    pub program: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub source: String,
    pub note: String,
    // 화면 표시용 학생 정보
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    /// 대상학년 정책과 어긋나는가 (자동으로 고치지 않고 경고만 한다 — 설계안 0-3)
    pub grade_mismatch: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EligibilityInput {
    pub student_id: i64,
    pub program: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostItem {
    pub code: String,
    pub name: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fee {
    pub item_code: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Department {
    pub id: i64,
    pub name: String,
    pub class_name: String,
    pub teacher: String,
    pub days: String,
    pub note: String,
    pub fees: Vec<Fee>,
    pub total: i64,
    /// 정원. `None` 이면 **미설정** — 0명이 아니다.
    pub capacity: Option<i64>,
    /// 수강 가능 학년. **빈 목록이면 미설정** — 전 학년도 전 학년 불가도 아니다.
    pub allowed_grades: Vec<i64>,
    /// 맞춤형 프로그램 1회당 기본 차시. **0 이면 맞춤형이 아니다.**
    pub custom_sessions: i64,
    /// 이 부서를 수강 중인 학생 수 (ACTIVE)
    pub enrollment_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentInput {
    pub name: String,
    pub class_name: Option<String>,
    pub teacher: Option<String>,
    pub days: Option<String>,
    pub note: Option<String>,
    pub fees: Vec<Fee>,
    /// 정원. `None` 이면 미설정. 1 미만은 받지 않는다.
    #[serde(default)]
    pub capacity: Option<i64>,
    /// 수강 가능 학년. 빈 목록이면 미설정.
    #[serde(default)]
    pub allowed_grades: Vec<i64>,
    /// 맞춤형 1회당 기본 차시. 0 이면 맞춤형이 아니다.
    #[serde(default)]
    pub custom_sessions: i64,
}

/// 지원정책 (연간한도 · 이월 · 대상학년 + 지원기간 목록)
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub id: i64,
    pub program: String,
    pub annual_limit: i64,
    pub carryover: bool,
    pub target_grades: String,
    pub label_fund: String,
    pub label_over: String,
    pub periods: Vec<Period>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub id: Option<i64>,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub limit_amount: i64,
    pub seq: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub years: Vec<Year>,
    pub current_year: Option<Year>,
    pub workspaces: Vec<Workspace>,
    pub current_workspace: Option<Workspace>,
    pub cost_items: Vec<CostItem>,
    pub db_path: String,
}

// ─────────────────────────────────────────────── Phase 2 — 수강 관리

/// 수강생 명단 한 줄. 금액은 `charge`(실제 청구액)에서 온다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Enrollment {
    pub id: i64,
    pub student_id: i64,
    pub department_id: i64,
    // 학생
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    /// 이 작업공간 기간에 유효한 지원제도
    pub programs: Vec<String>,
    // 부서
    pub dept_name: String,
    pub dept_class_name: String,
    /// 화면에 쓰는 부서 표시명 (`로봇과학A반`)
    pub dept_label: String,
    // 금액
    pub fees: Vec<Fee>,
    pub total: i64,
    /// 학생별로 따로 고친 금액이 하나라도 있는가
    pub has_override: bool,
    // 상태
    pub status: String,
    pub change_reason: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentInput {
    pub student_id: i64,
    pub department_id: i64,
    /// 비우면 부서 기준 수강료를 그대로 쓴다
    pub fees: Vec<Fee>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentFilter {
    pub department_id: Option<i64>,
    pub grade: Option<i64>,
    pub class_no: Option<String>,
    /// `VOUCHER` | `FREE_VOUCHER` | `BOTH` | `NONE`
    pub program: Option<String>,
    /// `ACTIVE` | `CANCELLED` | 비우면 전체
    pub status: Option<String>,
    /// 이름·부서명 통합 검색
    pub query: Option<String>,
}

/// 부서 기준금액과 실제 청구액이 어긋난 한 칸.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeDiff {
    pub enrollment_id: i64,
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub department_id: i64,
    pub dept_label: String,
    pub item_code: String,
    pub item_name: String,
    /// 지금 이 학생에게 매겨진 금액
    pub current: i64,
    /// 부서에 설정된 기준금액
    pub base: i64,
    /// 학생별로 따로 고쳐 둔 값인가
    pub is_overridden: bool,
    /// 이 **수강 건**에 학생별 수정 금액이나 추가징수·환불 기록이 있는가 (v0.1.15).
    /// 다른 항목 때문이어도 참이다 — 수강료 일괄 계산은 그런 수강을 통째로 건너뛴다.
    pub is_protected: bool,
}

/// 재반영에서 고른 칸 (SELECTED 방식)
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeePick {
    pub enrollment_id: i64,
    pub item_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    /// 실제로 바뀐 칸 수
    pub changed: i64,
    /// 손대지 않은 학생별 수정 칸 수
    pub kept: i64,
    /// 금액이 바뀐 수강 건수
    pub enrollments: i64,
}

/// 변경이력 한 줄.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLog {
    pub id: i64,
    pub at: String,
    pub workspace_name: String,
    pub kind: String,
    pub kind_label: String,
    pub target: String,
    pub before_value: String,
    pub after_value: String,
    pub reason: String,
}

/// 학생 상세정보 — 조회 전용. **정산 결과를 여기서 계산하지 않는다** (Phase 3).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentDetail {
    pub student: Student,
    /// 지원제도별 자격 (없으면 화면에 '해당없음')
    pub supports: Vec<SupportView>,
    /// 작업공간별 수강 내역 (최신 작업공간이 먼저)
    pub workspaces: Vec<WorkspaceEnrollments>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportView {
    pub program: String,
    pub program_label: String,
    /// 자격 행이 하나도 없으면 false → 화면에 '해당없음'
    pub eligible: bool,
    /// `2026-03-01 ~ 2026-08-31`, 기간이 없으면 `학년도 내내`
    pub periods: Vec<String>,
    /// 대상학년 정책과 어긋나는가
    pub grade_mismatch: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceEnrollments {
    pub workspace_id: i64,
    pub workspace_name: String,
    pub start_date: String,
    pub end_date: String,
    pub rows: Vec<Enrollment>,
    /// 이 작업공간에서 수강 중(ACTIVE)인 금액 합계
    pub active_total: i64,
}

// ─────────────────────────────────────────────── Phase 3 — 정산

/// 정산 생성 전 검사 결과 한 줄.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// `ERROR`면 정산을 진행할 수 없다. `WARN`이면 확인 후 진행할 수 있다.
    pub level: String,
    pub code: String,
    pub message: String,
}

/// 저장된 정산이 지금 자료와 견주어 최신인가 (설계안 8장).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementStatus {
    /// `NONE` | `FRESH` | `STALE_DATA` | `STALE_YEAR` | `STALE_PRIOR`
    pub state: String,
    pub message: String,
    pub settlement_id: Option<i64>,
    pub created_at: Option<String>,
    pub program_order: String,
    /// 낡음의 원인이 선행 작업공간이라면 그 이름
    pub prior_name: Option<String>,
    /// 그 선행 작업공간이 이전 지원기간인가
    pub prior_is_earlier_period: bool,
}

impl SettlementStatus {
    pub fn is_fresh(&self) -> bool {
        self.state == "FRESH"
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResult {
    pub settlement_id: i64,
    pub created_at: String,
    pub students: i64,
    pub allocs: i64,
    /// 배분한 총액 (= 원본 charge 총액)
    pub total: i64,
    pub warnings: Vec<Issue>,
}

/// 항목 × 재원 요약 한 줄 (설계안 9-1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryRow {
    pub item_code: String,
    pub item_name: String,
    pub self_pay: i64,
    pub voucher: i64,
    pub voucher_over: i64,
    pub free_voucher: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub rows: Vec<SummaryRow>,
    pub total: SummaryRow,
    /// 원본 charge 합계 — 아래 `balanced`가 false면 화면에 붉게 띄운다
    pub charge_total: i64,
    pub balanced: bool,
    pub created_at: String,
}

/// 정산 시점의 학생별 지원금 상태 (`settlement_budget`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub program: String,
    pub annual_limit: i64,
    pub period_name: String,
    pub period_limit: i64,
    pub carryover: bool,
    pub carry_in: i64,
    pub used_prior_periods: i64,
    pub used_in_period_before: i64,
    pub used_all_before: i64,
    pub capped_by_annual: bool,
    /// 이번 작업공간에서 쓸 수 있었던 금액
    pub available: i64,
    /// 이번 작업공간에서 실제로 쓴 금액
    pub used_now: i64,
    /// available − used_now
    pub period_left: i64,
    /// used_all_before + used_now
    pub annual_used: i64,
    /// annual_limit − annual_used
    pub annual_left: i64,
    /// 무제한 지원(v0.1.13). 참이면 한도·잔액 숫자를 보이지 않는다.
    pub unlimited: bool,
}

/// 수익자 탭 한 줄 — 학생 × 부서 (요구사항 §16).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfPayRow {
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub department_id: i64,
    pub dept_label: String,
    /// 항목별 학부모 부담액 (SELF_PAY + VOUCHER_OVER)
    pub fees: Vec<Fee>,
    pub total: i64,
    /// 그중 일반 수익자 부담금
    pub self_pay: i64,
    /// 그중 이용권 초과금
    pub voucher_over: i64,
    // 사연별 — 화면에서 구분해 보여 준다
    pub origin_plain: i64,
    pub origin_voucher: i64,
    pub origin_free: i64,
}

/// 이용권 · 자유수강권 탭 한 줄 — 학생 하나 (요구사항 §17·§18).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramRow {
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    /// 지원받은 금액 (항목별)
    pub used: Vec<Fee>,
    pub used_total: i64,
    /// 초과금 (이용권만 해당. 자유수강권은 비어 있고 수익자 탭으로 간다)
    pub over: Vec<Fee>,
    pub over_total: i64,
    pub budget: Option<BudgetView>,
}

/// 학생 상세정보의 지원제도 칸 (요구사항 §19).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportState {
    pub program: String,
    pub program_label: String,
    /// `NONE`(해당없음) | `BEFORE`(정산 전) | `STALE`(재정산 필요) | `OK`
    pub state: String,
    pub budget: Option<BudgetView>,
}

/// 차감 우선순위 편집용 한 줄.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorityRow {
    pub key: String,
    pub label: String,
    pub sort_order: i64,
    /// 부서 우선순위에서만 쓴다 — 이용권 대상자가 실제 수강 중인 인원
    pub voucher_students: i64,
}

/// 학생별 예외 한도 (`support_grant`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grant {
    pub id: i64,
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub program: String,
    /// null이면 연간 한도 예외, 값이 있으면 그 지원기간의 한도 예외
    pub period_id: Option<i64>,
    pub period_name: String,
    pub amount: i64,
    pub reason: String,
    /// 무제한 (v0.1.13)
    pub unlimited: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantInput {
    pub student_id: i64,
    pub program: String,
    pub period_id: Option<i64>,
    pub amount: i64,
    pub reason: Option<String>,
    /// 무제한 (v0.1.13). 연간 예외(period_id 없음)에만 쓴다.
    #[serde(default)]
    pub unlimited: bool,
}

// ─────────────────────────────────────────────── Phase 4 — 행정자료

/// 품의 한 열. `fund`는 안정된 코드이고 `label`은 그 학년도의 표시 이름이다.
///
/// `3학년 지원금` 같은 문구는 여기서만 만들어진다 — DB와 정산 엔진에는 학년
/// 개념이 들어가지 않는다 (설계안 3장).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalColumn {
    pub fund: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalRow {
    pub department_id: i64,
    pub dept_label: String,
    /// `columns` 차례대로의 금액
    pub amounts: Vec<i64>,
    pub total: i64,
}

/// 품의 집계 결과. **Excel writer는 이것을 받아 쓰기만 한다** (요구사항 §14).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub year_name: String,
    pub workspace_name: String,
    /// `강사료`, `교재·재료비` 등 사용자가 고른 품의 종류
    pub item_label: String,
    pub item_codes: Vec<String>,
    pub columns: Vec<ProposalColumn>,
    pub rows: Vec<ProposalRow>,
    /// 마지막 전체 합계 행
    pub total: ProposalRow,
    /// 고른 비용항목의 정산 총액 — 교차검증에 쓴다
    pub settlement_total: i64,
    pub balanced: bool,
    pub settled_at: String,
}

/// 품의로 뽑을 수 있는 종류 (요구사항 §10).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalKind {
    pub key: String,
    pub label: String,
    pub item_codes: Vec<String>,
}

/// 학생 한 명의 정산 내역 — 부서별 상세 팝업에 쓴다 (요구사항 §3·§4).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentAllocRow {
    pub department_id: i64,
    pub dept_label: String,
    pub item_code: String,
    pub item_name: String,
    pub fund: String,
    pub fund_label: String,
    pub origin: String,
    pub origin_label: String,
    pub amount: i64,
}

// ─────────────────────────────────────────────── 학생 단위 집계 (v0.1.4)
//
// 네 화면(학생별 징수 내역 · 수익자 · 방과후 이용권 · 자유수강권)이 같은 모양을
// 쓴다 — **목록에서 학생이 얼마인지 보고, 눌러서 왜 그 금액인지 본다.**
//
// 다만 **어디서 나온 돈인지는 화면마다 다르다.** 하나의 SQL로 억지로 합치지
// 않는 까닭이다.
//
//   학생별 징수 내역 → 원본 `charge` 전체
//   수익자          → 정산 배분 중 학부모 부담(SELF_PAY + VOUCHER_OVER)
//   방과후 이용권    → 정산 배분 중 이용권
//   자유수강권      → 정산 배분 중 자유수강권

/// 학생 한 명의 항목별 합계 — 목록 한 줄.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentSumRow {
    pub student_id: i64,
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    /// 이 작업공간 기간에 유효한 지원제도
    pub programs: Vec<String>,
    /// 항목별 합계 — 이 학생이 수강하는 모든 부서를 더한 값
    pub fees: Vec<Fee>,
    pub total: i64,
    /// 이 학생의 상세 줄 수. 누르면 이만큼 나온다
    pub details: i64,
}

/// 학생별 징수 내역 (행정자료).
///
/// **정산 결과가 아니다.** 학생에게 발생한 최종 수강료(`charge`) 기준이므로
/// 정산이 없거나 낡아도 조회된다 — 정산 전에 금액을 대조하는 자료다.
///
/// 필터는 **학생을 찾는 조건**이고, 금액은 언제나 찾은 학생의 **전체** 합계다.
/// `2학년`으로 걸러도 그 학생의 모든 부서가 더해진다. 그래서 `details`에는
/// 걸러진 부서만이 아니라 찾은 학생의 모든 수강 건이 들어간다 —
/// 그러지 않으면 목록 합계와 상세 합계가 어긋난다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeReport {
    /// 학생당 한 줄
    pub rows: Vec<StudentSumRow>,
    /// 부서별 상세 — 학생을 눌렀을 때와 Excel 둘째 장에 쓴다
    pub details: Vec<Enrollment>,
    /// 학생 수 (= `rows.len()`)
    pub students: i64,
    /// 수강 건수 (= `details.len()`)
    pub enrollments: i64,
    /// 항목별 총합 — 화면 요약과 Excel 합계 줄이 이 값을 그대로 쓴다
    pub fees: Vec<Fee>,
    pub total: i64,
}

/// 수익자 탭 (정산 결과). 목록은 학생별 합계, 상세는 부서별이다.
///
/// **원본 `charge`가 아니라 정산 스냅샷의 배분액이다.** 이용권으로 정상
/// 지원된 금액은 여기 들어오지 않는다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfPayReport {
    /// 학생당 한 줄
    pub rows: Vec<StudentSumRow>,
    /// 학생 × 부서 상세 — 지금까지 쓰던 줄 그대로다
    pub details: Vec<SelfPayRow>,
    /// 항목별 총합
    pub fees: Vec<Fee>,
    pub total: i64,
}

// ─────────────────────────────────────────────── 부서별 금액 Excel 수정 (v0.1.4)
//
// 부서 하나를 고른 뒤 그 부서 수강생의 금액을 Excel로 한꺼번에 고친다.
//
// **파일이 곧바로 DB를 바꾸지 않는다.** 먼저 무엇이 어떻게 바뀌는지 보여 주고,
// 사람이 [변경사항 반영]을 눌렀을 때만 한 트랜잭션으로 쓴다.

/// 실제로 바뀌는 칸 하나. 값이 같은 칸은 여기 들어오지 않는다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeChange {
    pub enrollment_id: i64,
    /// `1학년 가람반 3번 홍길동`
    pub student_label: String,
    pub item_code: String,
    pub item_name: String,
    pub before: i64,
    pub after: i64,
}

/// 반영하지 않는 줄과 그 까닭.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeRowIssue {
    /// Excel 화면의 행 번호
    pub line: usize,
    /// 파일에 적혀 있던 대로의 학생 표시
    pub label: String,
    pub message: String,
}

/// 반영 전 미리보기.
///
/// 검증은 **파일 전체**를 먼저 본다. 오류가 있으면 `token`이 비어 있고 아무것도
/// 반영할 수 없다 — 절반만 들어가는 일이 없어야 하기 때문이다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeePreview {
    /// 반영에 쓸 열쇠. 오류가 있으면 빈 문자열이다.
    pub token: String,
    pub file_name: String,
    /// `로봇과학A반`
    pub dept_label: String,
    /// 파일에서 읽은 자료 줄 수
    pub total: i64,
    /// 금액이 실제로 바뀌는 학생 수
    pub students: i64,
    /// 바뀌는 칸 수
    pub cells: i64,
    /// 찾았지만 값이 같아 바뀌지 않는 학생 수
    pub unchanged: i64,
    /// 이 부서에서 찾지 못한 줄
    pub unmatched: Vec<FeeRowIssue>,
    /// 형식이 잘못된 줄
    pub errors: Vec<FeeRowIssue>,
    pub changes: Vec<FeeChange>,
}

/// 반영 결과.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeApplyResult {
    /// 금액이 바뀐 학생 수
    pub students: i64,
    /// 바뀐 칸 수
    pub cells: i64,
}

// ─────────────────────────────────────────────── 추가징수 · 환불 (v0.1.5)
//
// 최초 징수 이후에 생긴 행정처리 기록이다. 수강생 명단(지금 얼마를 내는가)과
// 다른 자료이므로 금액을 만든 시점의 값으로 굳혀 둔다.

/// 조정 한 건의 항목별 금액.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentFee {
    pub item_code: String,
    pub item_name: String,
    /// 이 조정의 금액 — 추가징수면 더 걷을 돈, 환불이면 돌려줄 돈
    pub amount: i64,
    /// 환불 기준이 된 취소 직전 금액 (추가징수는 0)
    pub base_amount: i64,
    /// 마지막으로 사람이 확인한 그때의 원본 charge
    pub checked_charge: i64,
    /// 지금 수강생 명단의 charge
    pub current_charge: i64,
}

/// 조정 한 건 (= 수강 건 하나에 대한 추가징수 또는 환불).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adjustment {
    pub id: i64,
    pub kind: String,
    pub student_id: i64,
    pub enrollment_id: i64,
    pub department_id: i64,
    // 지금 정보 — 목록·필터·정렬이 쓴다
    pub grade: i64,
    pub class_no: String,
    pub student_no: i64,
    pub name: String,
    pub dept_label: String,
    /// 이 수강 건이 지금 수강중인가 취소인가
    pub enrollment_status: String,
    // 만든 때의 표시 — 반이나 부서명이 바뀌어도 그때를 알 수 있게 병기한다
    pub student_label_at: String,
    pub dept_label_at: String,
    pub occurred_on: String,
    pub note: String,
    pub fees: Vec<AdjustmentFee>,
    pub total: i64,
    /// 원본 금액이 달라져 사람이 확인해야 하는가
    pub needs_check: bool,
    pub created_at: String,
    /// 발생 유형: `LEGACY` · `ENROLL` · `CANCEL` · `DEPT_BATCH` · `INDIVIDUAL` (v0.1.9)
    pub source: String,
    /// 부서 일괄로 함께 생긴 기록이면 그 묶음
    pub batch_id: Option<i64>,
}

/// 부서 일괄 추가징수·환불 묶음 한 건 (v0.1.9).
///
/// 합계는 저장하지 않고 딸린 기록을 더해 낸다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingBatch {
    pub id: i64,
    pub department_id: i64,
    pub dept_label: String,
    pub occurred_on: String,
    pub note: String,
    pub created_at: String,
    /// 딸린 기록 수
    pub count: i64,
    /// 딸린 학생 수 (한 학생에게 환불·추가징수가 함께 생기면 기록은 둘)
    pub students: i64,
    pub refund_total: i64,
    pub additional_total: i64,
}

/// 부서 일괄 · 학생 개별 차액을 기록할지 (v0.1.9).
///
/// `register = false` 면 **금액만 고친다** — 잘못 넣은 값을 바로잡는 일이라 돈이
/// 오가지 않는다. `true` 면 고친 차액을 추가징수·환불 기록으로 남긴다. 어느
/// 방향인지는 사람이 고르지 않는다 — 금액이 줄었으면 환불, 늘었으면 추가징수다.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaRegister {
    pub register: bool,
    pub occurred_on: Option<String>,
    pub note: Option<String>,
}

/// 추가징수·환불 기록을 지우면 무엇이 되는가 (v0.1.9) — 지우기 전 확인창이 보여 준다.
///
/// 차액 기록(부서일괄·개별조정)은 지우면 **그 기록이 만든 금액 변화도 함께 되돌린다.**
/// 기존 기록(기존·중도추가·수강취소)은 예전처럼 기록만 지운다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertRow {
    pub adjustment_id: i64,
    pub kind: String,
    pub source: String,
    pub student_label: String,
    pub dept_label: String,
    /// 기록 금액 합계
    pub amount: i64,
    /// 금액을 되돌리는가 (차액 기록이면 true)
    pub reverts: bool,
    /// 지금 학생 금액 합계
    pub charge_before: i64,
    /// 지운 뒤 학생 금액 합계 (되돌리지 않으면 지금과 같다)
    pub charge_after: i64,
    /// 되돌릴 수 없어 막히는 까닭. 비어 있으면 지울 수 있다.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertPreview {
    pub rows: Vec<RevertRow>,
    /// 금액이 되돌려지는 학생 수
    pub students: i64,
    pub refund_total: i64,
    pub additional_total: i64,
    /// 하나라도 막히면 아무것도 지우지 않는다
    pub blocked: bool,
}

/// 부서 일괄 결과.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    /// 금액을 바꾼 칸 수
    pub changed: i64,
    pub batch_id: Option<i64>,
    pub refunds: i64,
    pub additionals: i64,
    pub refund_total: i64,
    pub additional_total: i64,
}

/// 추가징수·환불 관리 한 탭의 결과 — 학생별 합계 + 부서별 상세.
///
/// 학생별 징수 내역과 같은 모양이다. 다만 원본이 `charge` 가 아니라 이
/// 조정 기록이다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentReport {
    /// 학생당 한 줄
    pub rows: Vec<StudentSumRow>,
    /// 조정 건별 상세
    pub details: Vec<Adjustment>,
    pub students: i64,
    /// 조정 건수
    pub count: i64,
    /// 항목별 총합
    pub fees: Vec<Fee>,
    pub total: i64,
    /// 이 가운데 확인이 필요한 건수
    pub needs_check: i64,
}

/// 추가징수·환불 관리 화면이 한 번에 받는 것 — 두 탭 + 확인 필요 건수.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentView {
    pub additional: AdjustmentReport,
    pub refund: AdjustmentReport,
    /// 작업공간 전체(필터와 무관)의 확인 필요 건수 — 사이드바 배지에 쓴다
    pub needs_check_all: i64,
}

/// 추가징수·환불 관리 목록 조건.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentFilter {
    /// 발생일 기간 'YYYY-MM-DD'
    pub from: Option<String>,
    pub to: Option<String>,
    pub grade: Option<i64>,
    pub class_no: Option<String>,
    /// 부서는 **학생을 찾는 조건**이다 (학생별 징수 내역과 같은 원칙)
    pub department_id: Option<i64>,
    pub query: Option<String>,
    /// 발생 유형 필터 (v0.1.9). 비우면 모두.
    pub source: Option<String>,
}

/// 추가징수·환불을 만들 때 함께 받는 것.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentInput {
    /// 발생일. 비우면 오늘
    pub occurred_on: Option<String>,
    pub note: Option<String>,
}

/// 원본이 달라진 칸 하나 — 변경내역 확인 화면이 보여 준다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentDiff {
    pub adjustment_id: i64,
    pub kind: String,
    pub student_label: String,
    pub dept_label: String,
    pub occurred_on: String,
    pub item_code: String,
    pub item_name: String,
    /// 지금 기록에 들어 있는 조정 금액
    pub saved: i64,
    /// 지금 기준으로 다시 계산한 조정 금액
    pub suggested: i64,
    /// 마지막으로 확인한 그때의 원본 charge
    pub checked_charge: i64,
    /// 지금 원본 charge
    pub current_charge: i64,
    /// 환불 기준(취소 직전 금액). 추가징수는 0
    pub base_amount: i64,
    /// 지금 기준으로 다시 계산하면 음수가 되는가 — 그러면 반영할 수 없다
    pub negative: bool,
}

// ─────────────────────────────────────────── 작업공간 자료 가져오기 (v0.1.6)
//
// 새 기수를 시작할 때마다 부서와 수강생을 처음부터 다시 넣지 않도록, 같은
// 학년도의 다른 작업공간에서 **운영자료**를 옮겨 온다.
//
// 학생정보와 지원대상자는 학년도 소속이라 이미 공유된다 — 복제하지 않는다.
// 금액(charge·override)·추가징수·환불·정산은 지난 기간의 결과이므로 넘기지
// 않는다. 새 기간은 새 징수명단을 만드는 자리다.

/// 무엇을 가져올지.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCopyInput {
    pub source_workspace_id: i64,
    pub departments: bool,
    /// 수강생을 가져오려면 부서도 함께 가져와야 한다 — 수강은 부서를 가리키기
    /// 때문이다. 명령 계층이 이 규칙을 검사한다.
    pub enrollments: bool,
}

/// 만들기 전에 보여 주는 요약 — 무엇이 넘어오고 무엇이 넘어오지 않는지.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCopyPreview {
    pub source_workspace_id: i64,
    pub source_name: String,
    pub departments: i64,
    /// 가져올 수강 (수강중)
    pub active_enrollments: i64,
    /// 가져오지 않는 수강 (취소)
    pub cancelled_enrollments: i64,
    /// 가져오지 않는 것들 — 화면에 그대로 적는다
    pub adjustments: i64,
    pub settlements: i64,
    /// 학생별로 따로 고쳐 둔 금액 칸 수. 새 기간에는 넘기지 않는다
    pub overridden_cells: i64,
    /// 부서 차감 우선순위가 정해져 있는가
    pub has_priority: bool,
    /// 눈에 띄는 문제 — 조용히 건너뛰지 않고 여기 적는다
    pub warnings: Vec<String>,
}

/// 가져오기 결과.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCopyResult {
    pub workspace_id: i64,
    pub departments: i64,
    pub enrollments: i64,
    pub charges: i64,
}

// ─────────────────────────────────────────── 다중 정렬 · 페이지 (v0.1.6)

/// 정렬 한 칸. `key` 는 **미리 정해 둔 이름**이라야 한다 — 화면이 보낸 글자를
/// SQL 에 그대로 넣지 않는다.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortSpec {
    pub key: String,
    /// `ASC` | `DESC`
    pub dir: String,
}

/// 한 쪽 분량의 수강생 명단.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentPage {
    /// 이 쪽에 보일 줄만
    pub rows: Vec<Enrollment>,
    /// 필터에 걸린 전체 건수 (쪽 나누기 전)
    pub total: i64,
    /// 그 가운데 수강중
    pub active_total: i64,
    /// **필터에 걸린 수강중 전체**의 항목별 합계. 쪽을 나눠도 화면 아래 합계가
    /// 이 쪽만의 합이 되면 안 되므로 서버에서 센다.
    pub fees: Vec<Fee>,
    /// 위 합계의 총액
    pub amount_total: i64,
    /// 1부터
    pub page: i64,
    pub page_size: i64,
    pub page_count: i64,
}

/// 필터 드롭다운을 채울 값들.
///
/// 예전에는 전체 명단을 한 번 더 읽어 여기서 뽑았다. 쪽 나누기를 넣은 뒤에도
/// 그러면 무거운 조회가 그대로 남으므로, 서로 다른 값만 따로 읽는다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollmentFilterOptions {
    pub grades: Vec<i64>,
    /// 학년별 반 — `[["1", …], …]` 가 아니라 (학년, 반) 쌍으로 준다
    pub classes: Vec<GradeClass>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeClass {
    pub grade: i64,
    pub class_no: String,
}

// ─────────────────────────────────────────────── 부서별 수강현황 (v0.1.7)

/// 정원 대비 상태. 화면에서 색만으로 구분하지 않도록 **글로도 적는다.**
///
/// '부족'이라 하지 않는다 — 방과후는 정원을 꼭 채워야 하는 사업이 아니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CapacityStatus {
    /// 정원을 정하지 않았다
    Unset,
    /// 아직 자리가 있다
    Open,
    /// 정확히 정원까지 찼다
    Full,
    /// 정원을 넘겼다
    Over,
}

/// 부서(반) 한 줄의 수강현황.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeptCapacityRow {
    pub department_id: i64,
    pub name: String,
    pub class_name: String,
    pub teacher: String,
    pub days: String,
    /// 빈 목록이면 **대상 학년 미설정**
    pub allowed_grades: Vec<i64>,
    pub capacity: Option<i64>,
    /// ACTIVE 수강 건수. 같은 학생이 같은 반에 두 번 ACTIVE 일 수 없으므로
    /// (`enrollment_active_uq`) 이 값은 곧 학생 수이기도 하다.
    pub current_count: i64,
    /// 정원 미설정이면 `None`. **넘쳤으면 음수 그대로** 둔다.
    pub remaining: Option<i64>,
    /// 충원율(%). 소수 첫째 자리까지. 정원 미설정이면 `None`.
    pub fill_rate: Option<f64>,
    pub status: CapacityStatus,
}

/// 윗줄 요약.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapacitySummary {
    pub classes: i64,
    pub classes_with_capacity: i64,
    pub classes_without_capacity: i64,
    /// **정원을 정한 반만** 더한 값
    pub total_capacity: i64,
    /// 정원을 정한 반의 현재 수강 건수
    pub counted_current: i64,
    /// 전체 ACTIVE 수강 건수 (정원 미설정 반 포함)
    pub total_enrollments: i64,
    /// 전체 ACTIVE 수강 학생 수 (한 학생이 셋을 들어도 1)
    pub total_students: i64,
    /// 실제로 더 받을 수 있는 자리 — `sum(max(정원 - 현재, 0))`.
    /// 넘친 반의 음수가 다른 반의 빈자리를 깎아먹지 않게 한다.
    pub open_seats: i64,
    /// 정원을 정한 반의 평균 충원율(%)
    pub avg_fill_rate: Option<f64>,
    pub over_classes: i64,
}

/// 학년별 현황 한 줄.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeStatRow {
    pub grade: i64,
    /// 그 학년에서 방과후를 듣는 학생 수 (DISTINCT student_id)
    pub students: i64,
    /// 수강 건수 (한 학생이 셋을 들으면 3)
    pub enrollments: i64,
    /// 학년도에 등록된 그 학년 전체 학생 수
    pub total_students: i64,
    /// 참여율(%) = students / total_students. 분모가 0이면 `None`.
    pub join_rate: Option<f64>,
}

/// 요일별 현황 한 줄.
///
/// **여러 요일에 운영하는 반은 각 요일에 모두 센다.** 그래서 이 표의 세로
/// 합계는 전체 수강 건수보다 클 수 있다 (`CapacityStats::weekday_note`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekdayStatRow {
    /// `월`…`일`, 또는 요일을 읽을 수 없는 반을 모은 `미지정`
    pub day: String,
    pub classes: i64,
    pub enrollments: i64,
    pub classes_with_capacity: i64,
    pub total_capacity: i64,
    pub open_seats: i64,
}

/// `부서별 수강현황` 화면 한 벌.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapacityStats {
    pub summary: CapacitySummary,
    pub rows: Vec<DeptCapacityRow>,
    pub grades: Vec<GradeStatRow>,
    pub weekdays: Vec<WeekdayStatRow>,
}

/// 수강 가능 부서 찾기 한 줄의 판정.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SeatFinding {
    /// 대상 학년이고 정원도 정해져 있고 자리도 있다
    Open,
    /// 대상 학년이지만 정원을 정하지 않아 자리를 셀 수 없다
    CapacityUnknown,
    /// 수강 가능 학년이 미설정이라 이 학년이 대상인지 알 수 없다
    GradeUnknown,
    /// 대상 학년인데 정원까지 찼다
    Full,
    /// 대상 학년인데 정원을 넘겼다
    Over,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatRow {
    pub department_id: i64,
    pub name: String,
    pub class_name: String,
    pub teacher: String,
    pub days: String,
    pub allowed_grades: Vec<i64>,
    pub capacity: Option<i64>,
    pub current_count: i64,
    pub remaining: Option<i64>,
    pub finding: SeatFinding,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatQuery {
    pub grade: i64,
    /// 고르면 그 학생이 **이미 수강 중인 반**을 뺀다. 조회만 한다.
    pub student_id: Option<i64>,
    /// 켜면 정원 도달·초과 반도 함께 보여 준다
    #[serde(default)]
    pub include_closed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatResult {
    /// 요일별로 묶은 결과. `날짜 없음` 은 `미지정` 으로 모은다.
    pub by_day: Vec<SeatDayGroup>,
    /// 학생을 골라 제외한 반의 이름표 — 왜 안 보이는지 알려 주기 위해
    pub excluded: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatDayGroup {
    pub day: String,
    pub rows: Vec<SeatRow>,
}

// ─────────────────────────────────────────────── 학생 전출 (v0.1.8)

/// 전출 처리 전에 보여 줄 확인 내용.
///
/// **자동으로 아무것도 고치지 않는다.** 수강 취소는 담당자가 기존 화면에서
/// 해야 할 일이라, 여기서는 무엇이 걸려 있는지만 알려 준다.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferCheck {
    pub student_id: i64,
    pub student_label: String,
    /// 지금 수강 중인 건수 (ACTIVE)
    pub active_count: i64,
    /// 수강 중인 반 이름표 — 어디를 정리해야 하는지 바로 알 수 있게
    pub active_departments: Vec<String>,
    /// 지난 기록 (취소분 포함) — 전출해도 지우지 않는다는 것을 보여 준다
    pub past_enrollments: i64,
    /// 전출일이 오늘이거나 지났는데 수강이 남아 있는가
    pub blocked: bool,
}

// ─────────────────────────────────────────────── 맞춤형 강사료 (v0.1.8)

/// 수업일 한 칸의 판정. **저장하지 않고 계산한다.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionKind {
    /// 예정 요일이고 수업한다
    Normal,
    /// 예정 요일인데 쉰다 (0차시)
    Closed,
    /// 예정 요일이 아닌데 수업한다 (보강·추가)
    Extra,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDay {
    pub date: String,
    pub weekday: String,
    pub kind: SessionKind,
    pub sessions: i64,
    pub reason: String,
    /// 사람이 손대어 기본값과 달라진 날인가 (기본 차시로 되돌리기 가능)
    pub overridden: bool,
    /// 작업공간 공통 휴업일 때문에 쉬는 날인가
    pub from_closure: bool,
}

/// 부서 한 줄의 맞춤형 강사료.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFeeRow {
    pub department_id: i64,
    pub name: String,
    pub class_name: String,
    pub teacher: String,
    pub days: String,
    /// 1회당 기본 차시. 0이면 맞춤형이 아니다.
    pub base_sessions: i64,
    pub planned_days: i64,
    pub closed_days: i64,
    pub extra_days: i64,
    /// 실제로 수업하는 날 수 (차시가 1 이상인 날)
    pub counted_days: i64,
    pub total_sessions: i64,
    pub rate: i64,
    /// `총 인정 차시 × 차시당 단가`
    pub fee: i64,
    pub sessions_list: Vec<SessionDay>,
}

/// 기본 예정일과 이어지지 않는 예외 기록. **지우지 않고 알려 준다.**
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanSession {
    pub department_id: i64,
    pub department_label: String,
    pub date: String,
    pub sessions: i64,
    pub reason: String,
    /// 왜 검토가 필요한지 사람이 읽을 말
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFeeSummary {
    pub classes: i64,
    pub planned_days: i64,
    pub closed_days: i64,
    pub extra_days: i64,
    pub counted_days: i64,
    pub total_sessions: i64,
    pub total_fee: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFeeReport {
    pub year_name: String,
    pub workspace_name: String,
    pub start_date: String,
    pub end_date: String,
    pub rate: i64,
    pub summary: CustomFeeSummary,
    pub rows: Vec<CustomFeeRow>,
    pub closures: Vec<Closure>,
    /// 기간 밖이거나 효력이 없는 예외 — 조용히 지우지 않고 보여 준다
    pub orphans: Vec<OrphanSession>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Closure {
    pub id: i64,
    pub date: String,
    pub weekday: String,
    pub reason: String,
}
