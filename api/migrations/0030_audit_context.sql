-- Аудит админских действий: адрес клиента и идентификатор запроса (заполняются у действий, сделанных через админские маршруты). Идемпотентно.
alter table hub.audit_log add column if not exists ip text;
alter table hub.audit_log add column if not exists request_id text;
