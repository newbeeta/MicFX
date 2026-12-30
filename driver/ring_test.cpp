// Single-threaded host harness for the MicFX driver ring. GPL-3.0-or-later.
#include <algorithm>
#include <cassert>
#include <cstring>
#include <cstdint>
#include <cstdlib>
#include <vector>
#include <deque>
#include <random>
#include <iostream>
#define MICFX_COMMON_H
using PUCHAR=unsigned char*;
using ULONG=uint32_t;
using NTSTATUS=int;
using KSPIN_LOCK=int;
using KLOCK_QUEUE_HANDLE=int;
using BOOLEAN=bool;
using std::min;
#define FALSE false
#define STATUS_SUCCESS 0
#define STATUS_INSUFFICIENT_RESOURCES -1
#define RV_LOOPBACK_BYTES (48000*2*4*40/1000)
#define KeInitializeSpinLock(x)
#define KeAcquireInStackQueuedSpinLock(x,y)
#define KeReleaseInStackQueuedSpinLock(x)
#define PAGED_CODE()
#define RV_LOG(...)
#define ExAllocatePool2(x,y,z) calloc(1,y)
#define ExFreePool free
#define RtlZeroMemory(x,y) memset(x,0,y)
#define RtlCopyMemory memcpy
#define _In_reads_bytes_(x)
#define _Out_writes_bytes_(x)
#include "src/LoopbackBuffer.cpp"
int main(){
 auto &r=g_loopback;
 assert(r.Initialize()==0);
 std::deque<uint64_t> ref;
 std::mt19937 rng(19);
 for(int t=0;t<5000;t++){
   if(t%193==0){ref.clear();r.Reset();}
   std::vector<uint64_t> frames(1+rng()%2400,123);
   if(rng()%2){
     for(auto &x:frames){x=rng();ref.push_back(x);}
     while(ref.size()>RV_LOOPBACK_BYTES/8)ref.pop_front();
     r.Write(frames.data(),frames.size()*8);
   }else{
     r.Read(frames.data(),frames.size()*8);
     for(auto x:frames){assert(x==(ref.empty()?0:ref.front()));if(!ref.empty())ref.pop_front();}
   }
   assert(ref.size()*8==r.Filled());
 }
 r.Cleanup();
 std::cout<<"5000 ring operations passed\n";
}
