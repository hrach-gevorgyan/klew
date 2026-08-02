/* A plain, statically visible %let. Both references resolve. */

%let outlib = adam;
%let dsname = adsl;

data &outlib..&dsname;
   set sdtm.dm;
run;

proc sort data=&outlib..&dsname;
   by usubjid;
run;
