%macro check_dup(data=, by=, out=);

   proc sort data = &data out = _cd_sorted;
      by &by;
   run;

   data &out;
      set _cd_sorted;
      by &by;
      if not (first.%scan(&by, -1) and last.%scan(&by, -1));
   run;

   proc sql noprint;
      select count(*) into :_cd_n trimmed from &out;
   quit;

   %if &_cd_n > 0 %then %do;
      %put WARNING: &data has &_cd_n duplicate rows on &by..;
   %end;

   proc datasets library = work nolist;
      delete _cd_sorted;
   quit;

%mend check_dup;
