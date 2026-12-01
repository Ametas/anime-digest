module github.com/ametas/anime-digest/bots/moderation

go 1.26.0

require (
	github.com/ametas/anime-digest/libs/go v0.0.0
	github.com/go-telegram/bot v1.31.0
)

require (
	github.com/apapsch/go-jsonmerge/v2 v2.0.0 // indirect
	github.com/cespare/xxhash/v2 v2.3.0 // indirect
	github.com/google/uuid v1.6.0 // indirect
	github.com/oapi-codegen/runtime v1.9.1 // indirect
	github.com/redis/go-redis/v9 v9.24.0 // indirect
	go.uber.org/atomic v1.12.0 // indirect
	golang.org/x/sync v0.25.0 // indirect
	golang.org/x/sys v0.50.0 // indirect
)

replace github.com/ametas/anime-digest/libs/go => ../../libs/go
