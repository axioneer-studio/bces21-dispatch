export interface AgendaEvent {
  id: number
  calendar_id?: number | null
  /** Employé visé (congé, anniversaire). */
  employee_id?: number | null
  title: string
  starts_at: string
  ends_at: string | null
  all_day: boolean
  location: string | null
  description: string | null
  color: string
  is_automatic?: boolean
}

export interface AgendaCalendar {
  id: number
  name: string
  color: string
  position: number
  event_count: number
  /** Agenda des congés : permanent, ses événements visent un employé. */
  is_leave?: boolean
}
