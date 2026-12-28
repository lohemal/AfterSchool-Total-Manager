/**
 * Rust 명령 호출 묶음. 화면에서는 `invoke('...')`를 직접 쓰지 않고 여기만 쓴다.
 * 명령 이름의 오타가 화면 코드로 퍼지지 않게 하려는 것이다.
 */

import { invoke } from '@tauri-apps/api/core'

import type { SortSpec } from '@/lib/sortSpec'

import type {
  DeptCalc,
  FeeCalcReport,
  FeeDraft,
  FeeImportPreview,
  FeeSetting,
  AdjustTargets,
  BulkResult,
  DashCompare,
  DashDeptDetail,
  DashFilter,
  BulkTarget,
  RefundAdjustInput,
  RefundFundInput,
  RefundFundView,
  DreamEnter,
  DreamFileCheck,
  DreamKeyStatus,
  DreamReset,
  DreamSettings,
  DreamSession,
  DreamAllocation,
  DreamExport,
  DreamGradesSaved,
  DreamPriorityView,
  RevertPreview,
  BatchResult,
  BillingBatch,
  DeltaRegister,
  CustomFeeReport,
  TransferCheck,
  CapacityStats,
  SeatQuery,
  SeatResult,
  AppInfo,
  ApplyMode,
  ApplyResult,
  BackupFile,
  BackupInfo,
  BulkDeleteResult,
  Bootstrap,
  ChangeLog,
  Department,
  DepartmentInput,
  Eligibility,
  EligibilityInput,
  EligibilityView,
  Enrollment,
  EnrollmentFilter,
  EnrollmentInput,
  ExportResult,
  Ledger,
  LedgerStudent,
  FeeReport,
  Fee,
  FeeDiffView,
  FeePick,
  GenerateResult,
  Grant,
  GrantInput,
  ImportKind,
  ImportPreview,
  ImportResult,
  Issue,
  NoticeDetail,
  NoticeStatus,
  NoticeView,
  Period,
  PolicyView,
  PriorityRow,
  ProgramCode,
  Proposal,
  ProposalKind,
  ProgramRow,
  RestoreReport,
  RowIssue,
  AdjustmentDiff,
  EnrollmentFilterOptions,
  EnrollmentPage,
  WorkspaceCopyInput,
  WorkspaceCopyPreview,
  WorkspaceCopyResult,
  AdjustmentFilter,
  AdjustmentInput,
  AdjustmentView,
  FeeApplyResult,
  FeePreview,
  SelfPayReport,
  SettleExportKind,
  SettlementStatus,
  StudentAllocRow,
  Summary,
  SupportState,
  Student,
  StudentDetail,
  StudentFeeEdit,
  StudentFilter,
  ContactInput,
  StudentInput,
  Workspace,
  WorkspaceInput,
  Year,
} from './types'

/** Rust `AppError`. 화면에는 `message`만 보여준다. */
export interface AppError {
  code: string
  message: string
  detail?: string | null
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === 'object' && 'message' in e) {
    return String((e as AppError).message)
  }
  if (e instanceof Error) return e.message
  return '알 수 없는 오류가 발생했습니다.'
}

export const api = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  openFolder: (which: 'data' | 'exports' | 'backups' | 'logs') =>
    invoke<void>('open_folder', { which }),
  getSetting: (key: string) => invoke<string | null>('get_setting', { key }),
  setSetting: (key: string, value: string) => invoke<void>('set_setting', { key, value }),

  // 학년도
  yearList: () => invoke<Year[]>('year_list'),
  yearCreate: (yearNo: number, name: string) => invoke<number>('year_create', { yearNo, name }),
  yearUpdate: (id: number, name: string, startDate: string, endDate: string) =>
    invoke<void>('year_update', { id, name, startDate, endDate }),
  yearSetCurrent: (id: number) => invoke<void>('year_set_current', { id }),
  yearDelete: (id: number) => invoke<void>('year_delete', { id }),

  // 작업공간
  workspaceList: (yearId: number) => invoke<Workspace[]>('workspace_list', { yearId }),
  workspaceCreate: (yearId: number, input: WorkspaceInput) =>
    invoke<number>('workspace_create', { yearId, input }),
  workspaceUpdate: (id: number, input: WorkspaceInput) =>
    invoke<void>('workspace_update', { id, input }),
  workspaceDelete: (id: number) => invoke<void>('workspace_delete', { id }),
  workspaceSetCurrent: (id: number) => invoke<void>('workspace_set_current', { id }),
  /** 기간이 겹치는 다른 작업공간. 저장을 막지 않고 확인만 받는다. */
  workspaceOverlaps: (
    yearId: number,
    excludeId: number | null,
    startDate: string,
    endDate: string,
  ) => invoke<Workspace[]>('workspace_overlaps', { yearId, excludeId, startDate, endDate }),

  // 학생정보
  studentList: (yearId: number, filter: StudentFilter) =>
    invoke<Student[]>('student_list', { yearId, filter }),
  studentCreate: (yearId: number, input: StudentInput, contact: ContactInput) =>
    invoke<number>('student_create', { yearId, input, contact }),
  studentUpdate: (id: number, input: StudentInput, contact: ContactInput) =>
    invoke<void>('student_update', { id, input, contact }),
  studentDelete: (ids: number[]) => invoke<number>('student_delete', { ids }),
  studentDeleteAll: (yearId: number) =>
    invoke<BulkDeleteResult>('student_delete_all', { yearId }),

  // 지원대상자
  eligibilityList: (yearId: number, program: ProgramCode, query?: string) =>
    invoke<EligibilityView>('eligibility_list', { yearId, program, query: query ?? null }),
  eligibilityCreate: (yearId: number, input: EligibilityInput) =>
    invoke<number>('eligibility_create', { yearId, input }),
  eligibilityUpdate: (id: number, input: EligibilityInput) =>
    invoke<void>('eligibility_update', { id, input }),
  eligibilityDelete: (ids: number[]) => invoke<number>('eligibility_delete', { ids }),
  eligibilityDeleteAll: (yearId: number, program: ProgramCode) =>
    invoke<BulkDeleteResult>('eligibility_delete_all', { yearId, program }),

  // 부서정보
  departmentList: (workspaceId: number, query?: string) =>
    invoke<Department[]>('department_list', { workspaceId, query: query ?? null }),
  departmentCreate: (workspaceId: number, input: DepartmentInput) =>
    invoke<number>('department_create', { workspaceId, input }),
  departmentUpdate: (id: number, input: DepartmentInput) =>
    invoke<void>('department_update', { id, input }),
  departmentDelete: (ids: number[]) => invoke<number>('department_delete', { ids }),
  departmentDeleteAll: (workspaceId: number) =>
    invoke<BulkDeleteResult>('department_delete_all', { workspaceId }),
  capacityStats: (workspaceId: number) =>
    invoke<CapacityStats>('capacity_stats', { workspaceId }),
  capacityFindSeats: (workspaceId: number, query: SeatQuery) =>
    invoke<SeatResult>('capacity_find_seats', { workspaceId, query }),
  /** 화면 필터와 무관하게 작업공간 전체를 낸다 */
  capacityExport: (workspaceId: number) =>
    invoke<ExportResult>('capacity_export', { workspaceId }),

  // ── 전출 (v0.1.8)
  studentTransferCheck: (id: number, date: string | null) =>
    invoke<TransferCheck>('student_transfer_check', { id, date }),
  studentTransferSet: (id: number, date: string | null) =>
    invoke<void>('student_transfer_set', { id, date }),

  // ── 맞춤형 강사료 (v0.1.8)
  customFeeReport: (workspaceId: number, includeAll: boolean) =>
    invoke<CustomFeeReport>('custom_fee_report', { workspaceId, includeAll }),
  customClosureAdd: (workspaceId: number, date: string, reason: string) =>
    invoke<void>('custom_closure_add', { workspaceId, date, reason }),
  customClosureDelete: (id: number) => invoke<void>('custom_closure_delete', { id }),
  customSessionSet: (departmentId: number, date: string, sessions: number, reason: string) =>
    invoke<void>('custom_session_set', { departmentId, date, sessions, reason }),
  customSessionClear: (departmentId: number, date: string) =>
    invoke<void>('custom_session_clear', { departmentId, date }),
  customRateSet: (yearId: number, rate: number) =>
    invoke<void>('custom_rate_set', { yearId, rate }),
  /** 화면 필터와 무관하게 작업공간 전체를 낸다 */
  customFeeExport: (workspaceId: number) =>
    invoke<ExportResult>('custom_fee_export', { workspaceId }),

  // 지원금 정책 (설정 화면은 Phase 3)
  policyList: (yearId: number) => invoke<PolicyView[]>('policy_list', { yearId }),
  policySave: (
    yearId: number,
    program: ProgramCode,
    annualLimit: number,
    carryover: boolean,
    targetGrades: string,
    periods: Period[],
  ) =>
    invoke<void>('policy_save', {
      yearId,
      program,
      annualLimit,
      carryover,
      targetGrades,
      periods,
    }),

  // 수강 (Phase 2)
  enrollmentList: (workspaceId: number, filter: EnrollmentFilter) =>
    invoke<Enrollment[]>('enrollment_list', { workspaceId, filter }),
  enrollmentGet: (id: number) => invoke<Enrollment>('enrollment_get', { id }),
  enrollmentByDepartment: (workspaceId: number, departmentId: number) =>
    invoke<Enrollment[]>('enrollment_by_department', { workspaceId, departmentId }),
  departmentBaseFees: (departmentId: number) =>
    invoke<Fee[]>('department_base_fees', { departmentId }),
  /** `adjustment`를 주면 이 수강 건을 추가징수 대상으로 함께 등록한다 (한 트랜잭션). */
  enrollmentCreate: (
    workspaceId: number,
    input: EnrollmentInput,
    adjustment?: AdjustmentInput | null,
    /** 거짓이면 수강 변동 안내 대상으로 적지 않는다 */
    notice = true,
  ) =>
    invoke<number>('enrollment_create', {
      workspaceId,
      input,
      adjustment: adjustment ?? null,
      notice,
    }),
  enrollmentUpdateFees: (id: number, fees: Fee[], reason: string) =>
    invoke<void>('enrollment_update_fees', { id, fees, reason }),
  /**
   * `fees`를 주면 취소 후 최종 징수금액을 함께 확정한다 (한 트랜잭션).
   * `adjustment`를 주면 환불 대상으로 함께 등록한다 — 어느 항목이든 환불액이
   * 음수면 취소까지 통째로 되돌아간다.
   */
  enrollmentCancel: (
    id: number,
    fees: Fee[] | null,
    reason: string,
    adjustment?: AdjustmentInput | null,
  ) => invoke<void>('enrollment_cancel', { id, fees, reason, adjustment: adjustment ?? null }),
  /** `resetFees`가 true면 부서 기준금액으로 되돌린다. 기본은 그대로 둔다. */
  enrollmentRestore: (id: number, resetFees: boolean, reason: string) =>
    invoke<void>('enrollment_restore', { id, resetFees, reason }),

  // 수강 변동 안내 (v0.1.16)
  noticeList: (workspaceId: number) => invoke<NoticeView>('notice_list', { workspaceId }),
  /** 문자 작성용. 연락처가 들어 있으므로 화면에 보관하지 않는다 */
  noticeCompose: (ids: number[]) => invoke<NoticeDetail[]>('notice_compose', { ids }),
  /** 방금 추가·취소한 수강의 가장 나중 기록 */
  noticeLatest: (enrollmentId: number) =>
    invoke<number | null>('notice_latest', { enrollmentId }),
  noticeSetStatus: (ids: number[], status: Exclude<NoticeStatus, 'HELD'>) =>
    invoke<number>('notice_set_status', { ids, status }),
  enrollmentSaveStudentFees: (edits: StudentFeeEdit[], reason: string) =>
    invoke<number>('enrollment_save_student_fees', { edits, reason }),
  enrollmentFeeDiff: (workspaceId: number, departmentId: number | null) =>
    invoke<FeeDiffView>('enrollment_fee_diff', { workspaceId, departmentId }),
  enrollmentApplyFees: (args: {
    workspaceId: number
    departmentId: number | null
    mode: ApplyMode
    picks: FeePick[]
    reason: string
  }) => invoke<ApplyResult>('enrollment_apply_fees', args),

  // 변경이력 · 학생 상세정보
  changeLogList: (args: {
    yearId: number
    workspaceId?: number | null
    studentId?: number | null
    kind?: string | null
    limit?: number
  }) =>
    invoke<ChangeLog[]>('change_log_list', {
      yearId: args.yearId,
      workspaceId: args.workspaceId ?? null,
      studentId: args.studentId ?? null,
      kind: args.kind ?? null,
      limit: args.limit ?? 500,
    }),
  studentDetail: (yearId: number, studentId: number) =>
    invoke<StudentDetail>('student_detail', { yearId, studentId }),

  // 정산 (Phase 3)
  settlementStatus: (workspaceId: number) =>
    invoke<SettlementStatus>('settlement_status', { workspaceId }),
  settlementValidate: (workspaceId: number) =>
    invoke<Issue[]>('settlement_validate', { workspaceId }),
  /** 사람이 눌렀을 때만 부른다. 화면을 열 때 부르지 않는다. */
  settlementGenerate: (workspaceId: number) =>
    invoke<GenerateResult>('settlement_generate', { workspaceId }),
  settlementSummary: (workspaceId: number) =>
    invoke<Summary | null>('settlement_summary', { workspaceId }),
  settlementSelfPay: (workspaceId: number) =>
    invoke<SelfPayReport>('settlement_self_pay', { workspaceId }),
  settlementProgram: (workspaceId: number, program: ProgramCode) =>
    invoke<ProgramRow[]>('settlement_program', { workspaceId, program }),
  settlementStudentSupports: (workspaceId: number, studentId: number) =>
    invoke<SupportState[]>('settlement_student_supports', { workspaceId, studentId }),

  // 차감 우선순위
  priorityDeptList: (workspaceId: number) =>
    invoke<PriorityRow[]>('priority_dept_list', { workspaceId }),
  priorityDeptSave: (workspaceId: number, order: number[]) =>
    invoke<void>('priority_dept_save', { workspaceId, order }),
  priorityItemList: (workspaceId: number) =>
    invoke<PriorityRow[]>('priority_item_list', { workspaceId }),
  priorityItemSave: (workspaceId: number, order: string[]) =>
    invoke<void>('priority_item_save', { workspaceId, order }),

  // 학생별 예외 한도
  grantList: (yearId: number, program: ProgramCode) =>
    invoke<Grant[]>('grant_list', { yearId, program }),
  grantSave: (yearId: number, input: GrantInput) => invoke<number>('grant_save', { yearId, input }),
  grantDelete: (ids: number[]) => invoke<number>('grant_delete', { ids }),

  // 앱 정보 · 백업 · 복원 (Phase 5)
  appInfo: () => invoke<AppInfo>('app_info'),
  backupCreate: () => invoke<BackupFile>('backup_create'),
  backupList: () => invoke<BackupFile[]>('backup_list'),
  backupDelete: (name: string) => invoke<void>('backup_delete', { name }),
  /** 복원하지 않고 파일만 살펴본다. */
  backupInspect: (path: string) => invoke<BackupInfo>('backup_inspect', { path }),
  backupRestore: (name: string) => invoke<RestoreReport>('backup_restore', { name }),
  backupRestoreFile: (path: string) => invoke<RestoreReport>('backup_restore_file', { path }),
  enrollmentDeleteAll: (workspaceId: number) =>
    invoke<BulkDeleteResult>('enrollment_delete_all', { workspaceId }),

  // 행정자료 (Phase 4)
  proposalKinds: () => invoke<ProposalKind[]>('proposal_kinds'),
  proposalPreview: (workspaceId: number, kind: string) =>
    invoke<Proposal>('proposal_preview', { workspaceId, kind }),
  proposalExport: (workspaceId: number, kind: string) =>
    invoke<ExportResult>('proposal_export', { workspaceId, kind }),
  settlementStudentAllocs: (workspaceId: number, studentId: number) =>
    invoke<StudentAllocRow[]>('settlement_student_allocs', { workspaceId, studentId }),
  /** 최신 유효 정산일 때만 만들어진다. */
  settlementExport: (workspaceId: number, kind: SettleExportKind) =>
    invoke<ExportResult>('settlement_export', { workspaceId, kind }),
  /** 학생 × 부서 × 항목 × 재원 상세 (v0.1.10). 같은 규칙 — 최신 유효 정산일 때만. */
  settlementDetailExport: (workspaceId: number, kind: SettleExportKind) =>
    invoke<ExportResult>('settlement_detail_export', { workspaceId, kind }),

  // Excel
  excelTemplate: (kind: ImportKind) => invoke<ExportResult>('excel_template', { kind }),
  excelPreview: (args: {
    kind: ImportKind
    path: string
    yearId: number
    workspaceId?: number | null
    program?: ProgramCode | null
  }) =>
    invoke<ImportPreview>('excel_preview', {
      kind: args.kind,
      path: args.path,
      yearId: args.yearId,
      workspaceId: args.workspaceId ?? null,
      program: args.program ?? null,
    }),
  /** 학생별 징수 내역 — charge 기준. 정산과 무관하게 조회된다. */
  feeReport: (workspaceId: number, filter: EnrollmentFilter) =>
    invoke<FeeReport>('fee_report', { workspaceId, filter }),
  /** 화면 필터를 그대로 반영해 내려받는다. `cond`는 파일에 적히는 조건 문구. */
  feeReportExport: (workspaceId: number, filter: EnrollmentFilter, cond: string) =>
    invoke<ExportResult>('fee_report_export', { workspaceId, filter, cond }),

  // ── 부서별 금액 Excel 수정 (v0.1.4)
  deptFeeTemplate: (workspaceId: number, departmentId: number) =>
    invoke<ExportResult>('dept_fee_template', { workspaceId, departmentId }),
  deptFeePreview: (workspaceId: number, departmentId: number, path: string) =>
    invoke<FeePreview>('dept_fee_preview', { workspaceId, departmentId, path }),
  deptFeeApply: (workspaceId: number, token: string, reason: string) =>
    invoke<FeeApplyResult>('dept_fee_apply', { workspaceId, token, reason }),

  // ── 추가징수 · 환불 (v0.1.5)
  adjustmentView: (workspaceId: number, filter: AdjustmentFilter) =>
    invoke<AdjustmentView>('adjustment_view', { workspaceId, filter }),
  adjustmentNeedsCheck: (workspaceId: number) =>
    invoke<number>('adjustment_needs_check', { workspaceId }),
  adjustmentDiffs: (workspaceId: number) =>
    invoke<AdjustmentDiff[]>('adjustment_diffs', { workspaceId }),
  /** `mode`: `KEEP`(기존 금액 유지) | `APPLY`(현재 금액 반영) */
  adjustmentConfirm: (ids: number[], mode: 'KEEP' | 'APPLY') =>
    invoke<number>('adjustment_confirm', { ids, mode }),
  adjustmentDelete: (ids: number[]) => invoke<number>('adjustment_delete', { ids }),
  // ── 환불 재원 지정 (v0.1.13)
  refundFundView: (adjustmentId: number) =>
    invoke<RefundFundView>('refund_fund_view', { adjustmentId }),
  refundFundSave: (adjustmentId: number, items: RefundFundInput[]) =>
    invoke<RefundFundView>('refund_fund_save', { adjustmentId, items }),
  /** 기록별 지원금 환불 합 [기록id, 이용권, 자유수강권] */
  refundAdjustTargets: (workspaceId: number, studentId: number) =>
    invoke<AdjustTargets>('refund_adjust_targets', { workspaceId, studentId }),
  refundAdjustCreate: (input: RefundAdjustInput) => invoke<number>('refund_adjust_create', { input }),
  // ── 일괄 정산 (v0.1.13)
  settlementBulkTargets: (yearId: number, workspaceIds: number[] | null) =>
    invoke<BulkTarget[]>('settlement_bulk_targets', { yearId, workspaceIds }),
  settlementBulkRun: (yearId: number, workspaceIds: number[]) =>
    invoke<BulkResult[]>('settlement_bulk_run', { yearId, workspaceIds }),
  refundFundTotals: (workspaceId: number) =>
    invoke<[number, number, number][]>('refund_fund_totals', { workspaceId }),

  // ── 차액 추가징수·환불 (v0.1.9)
  /** 금액을 고치고, 원하면 차액을 추가징수·환불로 남긴다. 한 트랜잭션이다 */
  enrollmentUpdateFeesDelta: (id: number, fees: Fee[], reason: string, register: DeltaRegister) =>
    invoke<number[]>('enrollment_update_fees_delta', { id, fees, reason, register }),
  /** 부서 일괄. 고른 칸을 기준금액으로 맞추고, 원하면 차액을 묶음으로 남긴다 */
  adjustmentBatchCreate: (
    workspaceId: number,
    departmentId: number,
    picks: FeePick[],
    register: DeltaRegister,
    guarded = false,
  ) =>
    invoke<BatchResult>('adjustment_batch_create', {
      workspaceId,
      departmentId,
      picks,
      register,
      guarded,
    }),
  adjustmentBatches: (workspaceId: number) =>
    invoke<BillingBatch[]>('adjustment_batches', { workspaceId }),
  /** 묶음을 한 번에 지운다. 딸린 기록마다 그 차액을 학생 금액에 되돌린다 */
  adjustmentBatchDelete: (batchId: number) =>
    invoke<number>('adjustment_batch_delete', { batchId }),
  /** 지우면 금액이 어떻게 되는지 미리 본다. 아무것도 고치지 않는다 */
  adjustmentDeletePreview: (ids: number[]) =>
    invoke<RevertPreview>('adjustment_delete_preview', { ids }),
  adjustmentBatchDeletePreview: (batchId: number) =>
    invoke<RevertPreview>('adjustment_batch_delete_preview', { batchId }),
  adjustmentExport: (workspaceId: number, filter: AdjustmentFilter, cond: string) =>
    invoke<ExportResult>('adjustment_export', { workspaceId, filter, cond }),

  // ── 업무파일 저장 위치 (v0.1.5)
  exportDeliver: (from: string, to: string) => invoke<string>('export_deliver', { from, to }),
  exportDiscard: (path: string) => invoke<void>('export_discard', { path }),
  exportLastDir: () => invoke<string | null>('export_last_dir'),
  revealFile: (path: string) => invoke<void>('reveal_file', { path }),

  // ── 작업공간 자료 가져오기 · 쪽 나누기 (v0.1.6)
  workspaceCopyPreview: (sourceWorkspaceId: number) =>
    invoke<WorkspaceCopyPreview>('workspace_copy_preview', { sourceWorkspaceId }),
  /** `copy` 를 주면 부서·수강을 같은 트랜잭션에서 가져온다 */
  workspaceCreateWithCopy: (
    yearId: number,
    input: WorkspaceInput,
    copy?: WorkspaceCopyInput | null,
  ) =>
    invoke<WorkspaceCopyResult>('workspace_create_with_copy', {
      yearId,
      input,
      copy: copy ?? null,
    }),
  /** 한 쪽만 읽는다. Excel 은 이 명령을 쓰지 않는다 */
  enrollmentPage: (
    workspaceId: number,
    filter: EnrollmentFilter,
    sort: SortSpec[],
    page: number,
    pageSize: number,
  ) =>
    invoke<EnrollmentPage>('enrollment_page', { workspaceId, filter, sort, page, pageSize }),
  enrollmentFilterOptions: (workspaceId: number) =>
    invoke<EnrollmentFilterOptions>('enrollment_filter_options', { workspaceId }),

  /** `notice`: 새로 생긴 수강을 안내 대상으로도 적는다 (수강 명단만) */
  excelCommit: (
    token: string,
    yearId: number,
    workspaceId?: number | null,
    notice = false,
    clearRenamed: boolean | null = null,
  ) =>
    invoke<ImportResult>('excel_commit', {
      token,
      yearId,
      workspaceId: workspaceId ?? null,
      notice,
      clearRenamed,
    }),
  excelExport: (args: {
    kind: ImportKind
    yearId: number
    workspaceId?: number | null
    program?: ProgramCode | null
    filter?: StudentFilter | null
    enrollmentFilter?: EnrollmentFilter | null
    /** 학생정보에서만 쓴다. 기본은 미포함 */
    withContact?: boolean
  }) =>
    invoke<ExportResult>('excel_export', {
      kind: args.kind,
      yearId: args.yearId,
      workspaceId: args.workspaceId ?? null,
      program: args.program ?? null,
      filter: args.filter ?? null,
      enrollmentFilter: args.enrollmentFilter ?? null,
      withContact: args.withContact ?? false,
    }),
  excelExportIssues: (issues: RowIssue[], headers: string[]) =>
    invoke<ExportResult>('excel_export_issues', { issues, headers }),

  // 방과후드림 결제관리 (P2) — 파일은 읽기만 한다
  dreamEnter: () => invoke<DreamEnter>('dream_enter'),
  dreamSettings: (workspaceId: number) => invoke<DreamSettings>('dream_settings', { workspaceId }),
  dreamSetOrgCode: (code: string) => invoke<string>('dream_set_org_code', { code }),
  dreamSetBillingMonth: (workspaceId: number, month: string) =>
    invoke<string>('dream_set_billing_month', { workspaceId, month }),
  dreamCheckFile: (workspaceId: number, path: string) =>
    invoke<DreamFileCheck>('dream_check_file', { workspaceId, path }),
  dreamKeyStatus: () => invoke<DreamKeyStatus>('dream_key_status'),
  dreamResetIdentity: () => invoke<DreamReset>('dream_reset_identity'),

  // 방과후드림 매칭 · 검증 (P3) — 파일 값은 서버가 고른 자리에서 다시 읽는다
  dreamStart: (workspaceId: number, path: string, sha256: string) =>
    invoke<DreamSession>('dream_start', { workspaceId, path, sha256 }),
  dreamRevalidate: (jobId: number, path: string) =>
    invoke<DreamSession>('dream_revalidate', { jobId, path }),
  dreamConfirmIdentities: (jobId: number, path: string, picks: [number, number][]) =>
    invoke<DreamSession>('dream_confirm_identities', { jobId, path, picks }),
  dreamConfirmBirths: (jobId: number, path: string, keys: number[]) =>
    invoke<DreamSession>('dream_confirm_births', { jobId, path, keys }),
  dreamConfirmCourse: (jobId: number, path: string, courseCode: string, departmentId: number) =>
    invoke<DreamSession>('dream_confirm_course', { jobId, path, courseCode, departmentId }),
  dreamPriority: (workspaceId: number) => invoke<DreamPriorityView>('dream_priority', { workspaceId }),
  dreamSaveDeptPriority: (workspaceId: number, order: number[]) =>
    invoke<DreamPriorityView>('dream_save_dept_priority', { workspaceId, order }),
  dreamSaveItemOrder: (workspaceId: number, order: string[]) =>
    invoke<DreamPriorityView>('dream_save_item_order', { workspaceId, order }),
  dreamSetAppliedGrades: (workspaceId: number, grades: number[]) =>
    invoke<DreamGradesSaved>('dream_set_applied_grades', { workspaceId, grades }),
  dreamConfirmCourses: (jobId: number, path: string, picks: [string, number][]) =>
    invoke<DreamSession>('dream_confirm_courses', { jobId, path, picks }),
  dreamAllocate: (jobId: number, path: string) => invoke<DreamAllocation>('dream_allocate', { jobId, path }),
  dreamAllocation: (jobId: number, path: string) => invoke<DreamAllocation>('dream_allocation', { jobId, path }),
  dreamExport: (jobId: number, path: string, outPath: string, transferDate: string) =>
    invoke<DreamExport>('dream_export', { jobId, path, outPath, transferDate }),

  // ── 대시보드 비교. compareIds 가 null 이면 날짜상 바로 앞 작업공간, 빈 목록이면 비교 없음
  dashboardCompare: (workspaceId: number, compareIds: number[] | null) =>
    invoke<DashCompare>('dashboard_compare', { workspaceId, compareIds }),
  dashboardDeptDetail: (workspaceId: number, compareIds: number[], key: number) =>
    invoke<DashDeptDetail>('dashboard_dept_detail', { workspaceId, compareIds, key }),
  dashboardExport: (
    workspaceId: number,
    compareIds: number[],
    withStudents: boolean,
    filter: DashFilter | null,
  ) =>
    invoke<ExportResult>('dashboard_export', { workspaceId, compareIds, withStudents, filter }),

  // ── 지원금 사용 대장 (v0.1.13)
  ledgerView: (yearId: number, program: ProgramCode, periodId: number | null) =>
    invoke<Ledger>('ledger_view', { yearId, program, periodId }),
  ledgerStudent: (yearId: number, program: ProgramCode, periodId: number | null, studentId: number) =>
    invoke<LedgerStudent>('ledger_student', { yearId, program, periodId, studentId }),
  ledgerSummaryExport: (yearId: number, program: ProgramCode, periodId: number | null) =>
    invoke<ExportResult>('ledger_summary_export', { yearId, program, periodId }),
  ledgerDetailExport: (
    yearId: number,
    program: ProgramCode,
    periodId: number | null,
    studentId: number | null,
  ) => invoke<ExportResult>('ledger_detail_export', { yearId, program, periodId, studentId }),

  // ── 수강료 자동 계산 (v0.1.15)
  /** 부서와 계산 방법을 한 번에 저장한다. id 가 null 이면 새로 만든다 */
  departmentSave: (
    workspaceId: number,
    id: number | null,
    input: DepartmentInput,
    setting: FeeSetting | null,
  ) => invoke<number>('department_save', { workspaceId, id, input, setting }),
  feeRuleGet: (departmentId: number) => invoke<FeeSetting>('fee_rule_get', { departmentId }),
  feeRuleDraft: (workspaceId: number, draft: FeeDraft) =>
    invoke<DeptCalc>('fee_rule_draft', { workspaceId, draft }),
  feeCalcPreview: (workspaceId: number) =>
    invoke<FeeCalcReport>('fee_calc_preview', { workspaceId }),
  feeCalcApply: (
    workspaceId: number,
    picks: { departmentId: number; expected: { itemCode: string; amount: number }[] }[],
  ) => invoke<{ departmentIds: number[] }>('fee_calc_apply', { workspaceId, picks }),
  feeRuleImportPreview: (workspaceId: number, sourceId: number | null) =>
    invoke<FeeImportPreview>('fee_rule_import_preview', { workspaceId, sourceId }),
  feeRuleImport: (workspaceId: number, sourceId: number, departmentIds: number[]) =>
    invoke<number>('fee_rule_import', { workspaceId, sourceId, departmentIds }),
}

export type { Eligibility, Student, Department, Workspace, Year }
