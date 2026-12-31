package main
import (
 "context"
 "encoding/json"
 "fmt"
 "log"
 "net"
 "net/http"
 "os"
 "os/signal"
 "strconv"
 "strings"
 "syscall"
 "time"
)
type Reply struct { Id int64 `json:"id"`; Checksum int64 `json:"checksum"` }
func main() {
 if len(os.Args)!=2 { log.Fatal("port required") }
 listener,e:=net.Listen("tcp","127.0.0.1:"+os.Args[1]); if e!=nil{log.Fatal(e)}
 srv:=&http.Server{
 ReadTimeout:3*time.Second, ReadHeaderTimeout:3*time.Second, WriteTimeout:3*time.Second,
 MaxHeaderBytes:8192,
 Handler:http.HandlerFunc(func(w http.ResponseWriter,r *http.Request){
  if r.Method!="GET"||!strings.HasPrefix(r.URL.Path,"/bench/") {http.NotFound(w,r);return}
  id,e:=strconv.ParseInt(strings.TrimPrefix(r.URL.Path,"/bench/"),10,64)
  if e!=nil{http.Error(w,"invalid",400);return}
  data,e:=json.Marshal(Reply{id,id%97});if e!=nil{http.Error(w,"error",500);return}
  w.Header().Set("Content-Type","application/json")
  w.Header().Set("Content-Length",strconv.Itoa(len(data)))
  _,_=w.Write(data)
 }),
 }
 srv.SetKeepAlivesEnabled(false)
 sig:=make(chan os.Signal,1);signal.Notify(sig,syscall.SIGTERM,os.Interrupt)
 go func(){<-sig;ctx,cancel:=context.WithTimeout(context.Background(),5*time.Second);defer cancel();_ = srv.Shutdown(ctx)}()
 fmt.Fprintln(os.Stderr,"listening")
 if e=srv.Serve(listener);e!=nil&&e!=http.ErrServerClosed{log.Fatal(e)}
}
