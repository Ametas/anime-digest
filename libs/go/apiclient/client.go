// Package apiclient — Go-клиент к API. Файл client.gen.go генерируется командой `make gen`
// из contracts/openapi.yaml, руками его не правим; здесь только тонкая обвязка.
package apiclient

//go:generate sh -c "cd ../../../deploy/codegen && GOWORK=off go tool oapi-codegen -config ../../libs/go/apiclient/oapi-codegen.yaml -o ../../libs/go/apiclient/client.gen.go ../../contracts/openapi.yaml"

import (
	"context"
	"net/http"
	"time"
)

// ServiceTokenHeader — заголовок сервис-к-сервису авторизации.
const ServiceTokenHeader = "X-Service-Token"

// New создаёт клиент, который подписывает каждый запрос токеном сервиса.
func New(baseURL, serviceToken string) (*ClientWithResponses, error) {
	return NewClientWithResponses(baseURL,
		WithHTTPClient(&http.Client{Timeout: 10 * time.Second}),
		WithRequestEditorFn(func(_ context.Context, req *http.Request) error {
			req.Header.Set(ServiceTokenHeader, serviceToken)
			return nil
		}),
	)
}
