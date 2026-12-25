-- Импорт списка открыт на бесплатном тарифе (решение владельца от 25.12.2026): от перегрузки защищает лимит записей.
update billing.plan_features set enabled = true where plan_code = 'free' and feature_key = 'diary.import';
