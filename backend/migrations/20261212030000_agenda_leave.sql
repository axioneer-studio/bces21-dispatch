-- Agenda : l'agenda des congés est permanent (kind = 'leave', un seul), et un
-- événement peut être rattaché à un employé (congé). L'agenda est marqué au
-- démarrage (database::bootstrap) : celui nommé « Congés », sinon un nouveau.
ALTER TABLE agenda_calendars ADD COLUMN IF NOT EXISTS kind VARCHAR(16);
CREATE UNIQUE INDEX IF NOT EXISTS ux_agenda_calendars_kind ON agenda_calendars (kind) WHERE kind IS NOT NULL;
ALTER TABLE agenda_events ADD COLUMN IF NOT EXISTS employee_id INTEGER REFERENCES employees (id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS ix_agenda_events_employee_id ON agenda_events (employee_id);
