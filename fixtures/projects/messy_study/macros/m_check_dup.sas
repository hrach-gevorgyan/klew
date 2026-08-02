%macro check_dup(ds=, by=, out=work.dupcheck);

   proc sort data=&ds out=work._dupsrt;
      by &by;
   run;

   data &out;
      set work._dupsrt;
      by &by;
      if not (first.%scan(&by, -1) and last.%scan(&by, -1));
   run;

   %chkobs(ds=&out);

%mend check_dup;
