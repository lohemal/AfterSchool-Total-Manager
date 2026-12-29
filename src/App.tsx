import { useQueryClient } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom'

import { AppShell } from '@/components/AppShell'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { ToastProvider } from '@/components/Toast'
import { Button } from '@/components/ui'
import { errorMessage } from '@/ipc/api'
import { useFeature, type FeatureKey } from '@/lib/feature'
import { AppProvider, useApp } from '@/lib/useApp'
import { AdjustmentPage } from '@/pages/AdjustmentPage'
import { ChangeLogPage } from '@/pages/ChangeLogPage'
import { DashboardPage } from '@/pages/DashboardPage'
import { DepartmentsPage } from '@/pages/DepartmentsPage'
import { EligibilityPage } from '@/pages/EligibilityPage'
import { NoticePage } from '@/pages/NoticePage'
import { PolicyPage } from '@/pages/PolicyPage'
import { DreamPaymentPage } from '@/pages/DreamPaymentPage'
import { FreeVoucherPage, VoucherPage } from '@/pages/ProgramResultPage'
import { FeeReportPage } from '@/pages/FeeReportPage'
import { FreeVoucherLedgerPage, VoucherLedgerPage } from '@/pages/LedgerPage'
import { ProposalPage } from '@/pages/ProposalPage'
import { CapacityPage } from '@/pages/CapacityPage'
import { CustomFeePage } from '@/pages/CustomFeePage'
import { RosterPage } from '@/pages/RosterPage'
import { SelfPayPage } from '@/pages/SelfPayPage'
import { SettlementPage } from '@/pages/SettlementPage'
import { StartPage } from '@/pages/StartPage'
import { StudentDetailPage } from '@/pages/StudentDetailPage'
import { StudentsPage } from '@/pages/StudentsPage'
import { SystemPage } from '@/pages/SystemPage'
import { WelcomePage } from '@/pages/WelcomePage'
import { WorkspacesPage } from '@/pages/WorkspacesPage'

export default function App() {
  return (
    <ToastProvider>
      <ErrorBoundary name="앱">
        <Boot />
      </ErrorBoundary>
    </ToastProvider>
  )
}

function Boot() {
  const qc = useQueryClient()

  return (
    <AppProvider
      fallback={({ loading, error, retry }) => {
        if (loading) {
          return (
            <div style={{ display: 'grid', placeItems: 'center', height: '100%' }}>
              <span className="spin" />
            </div>
          )
        }
        if (error) {
          return (
            <div style={{ display: 'grid', placeItems: 'center', height: '100%' }}>
              <div className="card" style={{ padding: 20, maxWidth: 420 }}>
                <div className="notice notice--bad">
                  <span aria-hidden>✕</span>
                  <div>{errorMessage(error)}</div>
                </div>
                <Button variant="primary" onClick={retry}>
                  다시 시도
                </Button>
              </div>
            </div>
          )
        }
        return null
      }}
    >
      <Shell onYearCreated={() => void qc.invalidateQueries()} />
    </AppProvider>
  )
}

function Shell({ onYearCreated }: { onYearCreated: () => void }) {
  return (
    <HashRouter>
      <Routes>
        <Route element={<AppShell />}>
          <Route index element={<Guard>{<DashboardPage />}</Guard>} />
          <Route path="start" element={<Guard>{<StartPage />}</Guard>} />
          <Route path="workspaces" element={<Guard>{<WorkspacesPage />}</Guard>} />
          <Route path="students" element={<Guard>{<StudentsPage />}</Guard>} />
          <Route path="eligibility" element={<Guard>{<EligibilityPage />}</Guard>} />
          <Route path="departments" element={<Guard>{<DepartmentsPage />}</Guard>} />

          <Route path="roster" element={<Guard>{<RosterPage />}</Guard>} />
          <Route path="capacity" element={<Guard>{<CapacityPage />}</Guard>} />
          <Route path="student-detail" element={<Guard>{<StudentDetailPage />}</Guard>} />
          <Route path="notices" element={<Guard>{<NoticePage />}</Guard>} />
          <Route path="adjustments" element={<Guard>{<AdjustmentPage />}</Guard>} />
          <Route path="changes" element={<Guard>{<ChangeLogPage />}</Guard>} />
          <Route path="settlement" element={<Guard>{<SettlementPage />}</Guard>} />
          <Route path="self-pay" element={<Guard>{<SelfPayPage />}</Guard>} />
          <Route path="voucher" element={<Guard>{<VoucherPage />}</Guard>} />
          <Route path="free-voucher" element={<Guard>{<FreeVoucherPage />}</Guard>} />
          <Route path="dream-payment" element={<FeatureGate feature="dreamPayment"><DreamPaymentPage /></FeatureGate>} />
          <Route path="ledger/voucher" element={<Guard>{<VoucherLedgerPage />}</Guard>} />
          <Route path="ledger/free-voucher" element={<Guard>{<FreeVoucherLedgerPage />}</Guard>} />
          <Route path="policy" element={<Guard>{<PolicyPage />}</Guard>} />
          <Route path="proposal" element={<Guard>{<ProposalPage />}</Guard>} />
          <Route path="fee-report" element={<Guard>{<FeeReportPage />}</Guard>} />
          <Route path="custom-fee" element={<FeatureGate feature="customFee"><CustomFeePage /></FeatureGate>} />
          <Route path="system" element={<Guard>{<SystemPage />}</Guard>} />
        </Route>
      </Routes>
      <YearGate onCreated={onYearCreated} />
    </HashRouter>
  )
}

/** 학년도가 없으면 화면 대신 시작 화면을 덮어씌운다. */
function YearGate({ onCreated }: { onCreated: () => void }) {
  const app = useApp()
  if (app.year) return null
  return (
    <div style={{ position: 'fixed', inset: 0, zIndex: 30 }}>
      <WelcomePage onCreated={onCreated} />
    </div>
  )
}

/** 숨겼거나 설정을 읽지 못한 기능의 주소는 대시보드로 보낸다. 읽는 동안에는 비워 둔다 */
function FeatureGate({ feature, children }: { feature: FeatureKey; children: ReactNode }) {
  const f = useFeature(feature)
  if (f.pending) return null
  return f.on ? <Guard>{children}</Guard> : <Navigate to="/" replace />
}

function Guard({ children }: { children: ReactNode }) {
  return <ErrorBoundary name="화면">{children}</ErrorBoundary>
}
