/* Name literals: 'text'n is an identifier, not a string. They appear in real
   clinical code wherever data came out of Excel or a CRO extract with spaces
   in the column names. A lexer that treats 'AE Log'n as a string literal
   loses a dataset reference entirely — a silent lineage hole. */

options validvarname=any validmemname=extend;

data work.'ae log'n;
   set raw.'Adverse Events 2024'n;
   'subject id'n   = subject_number;
   'onset date'n   = onset;
   "double quoted"n = 1;
run;

proc sort data=work.'ae log'n out=work.ae_clean;
   by 'subject id'n;
run;

proc sql;
   create table work.'joined set'n as
      select a.'subject id'n, b.arm
        from work.'ae log'n as a
        left join sdtm.dm   as b
          on a.'subject id'n = b.subjid;
quit;
