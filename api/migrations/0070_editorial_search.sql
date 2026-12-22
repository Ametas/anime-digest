-- Ход поиска тем рубрики: что проверено, что подошло и чем кончилось. Пишет API (services/editorial/search.rs), показывает админка.
alter table hub.editorial_rubrics add column if not exists search jsonb;

-- Модель, которая читает источники (статьи, новости) и выписывает факты; пусто — та же, что пишет пост.
alter table hub.editorial_rubrics add column if not exists reader text;

-- Статьи теперь читаются целиком, а не только раздел о производстве: прежние «пустые» тайтлы и темы стоит проверить заново.
delete from hub.editorial_topics where state='empty' and rubric in ('details','microscope');
