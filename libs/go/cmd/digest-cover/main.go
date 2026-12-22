// Утилита подготовки JPEG для фоновой задачи API. В stdout пишем только изображение.
package main

import (
	"io"
	"log"
	"os"

	"github.com/ametas/anime-digest/libs/go/digestcover"
)

func main() {
	var data []byte
	var err error
	switch {
	case len(os.Args) == 4 && os.Args[1] == "--binge":
		poster, readErr := io.ReadAll(io.LimitReader(os.Stdin, digestcover.PosterLimit+1))
		if readErr != nil {
			poster = nil
		}
		data, err = digestcover.Binge(os.Args[2], os.Args[3], poster)
	case len(os.Args) == 3:
		data, err = digestcover.Render(os.Args[1], os.Args[2])
	default:
		log.Fatal("expected author and date")
	}

	if err != nil {
		log.Fatal(err)
	}
	if _, err = os.Stdout.Write(data); err != nil {
		log.Fatal(err)
	}
}
