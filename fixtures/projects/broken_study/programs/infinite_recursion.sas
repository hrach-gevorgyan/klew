/*----------------------------------------------------------------------
  Mutual recursion with no base case, plus a macro that calls itself.
  Klew must hit its recursion limit and emit RecursionLimitReached rather
  than exhausting the stack (CONSTRAINTS.md C4).
  ----------------------------------------------------------------------*/

%macro ping(n=);
   data work.ping_&n;
      set sdtm.dm;
   run;
   %pong(n=&n);
%mend ping;

%macro pong(n=);
   data work.pong_&n;
      set sdtm.ae;
   run;
   %ping(n=&n);
%mend pong;

%macro self;
   %self;
%mend self;

%ping(n=1);
%self;
